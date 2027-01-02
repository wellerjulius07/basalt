// Relay between phone and PC. It only ever sees encrypted blobs: the key stays on the two devices.
import { DurableObject, env, exports } from "cloudflare:workers";
import { page } from "./page";

const MAX_BLOB = 400_000;
/** A row in the storage may hold 2 MB. */
const MAX_NOTES = 1_800_000;
/** What the PC publishes: today's state and the notes the user shared. Each has its own table. */
type Shelf = "stand" | "notizen";
const MAX_WAITING = 1000;
const DAY = 86_400_000;
/** The PC refuses entries older than 60 days, so nothing useful is lost. */
const KEEP = 60 * DAY;

type Row = { seq: number; id: string; blob: string };

export class Box extends DurableObject {
	constructor(ctx: DurableObjectState, e: Cloudflare.Env) {
		super(ctx, e);
		ctx.storage.sql.exec(
			"CREATE TABLE IF NOT EXISTS ops (seq INTEGER PRIMARY KEY AUTOINCREMENT, id TEXT NOT NULL UNIQUE, blob TEXT NOT NULL)",
		);
		for (const t of ["stand", "notizen"]) {
			ctx.storage.sql.exec(
				`CREATE TABLE IF NOT EXISTS ${t} (one INTEGER PRIMARY KEY CHECK (one = 1), nr INTEGER NOT NULL, blob TEXT NOT NULL)`,
			);
		}
		// added later: when an entry arrived
		const cols = ctx.storage.sql.exec<{ name: string }>("PRAGMA table_info(ops)").toArray();
		if (!cols.some((c) => c.name === "am")) {
			ctx.storage.sql.exec("ALTER TABLE ops ADD COLUMN am INTEGER NOT NULL DEFAULT 0");
			ctx.storage.sql.exec("UPDATE ops SET am = ?", Date.now());
		}
	}
	/** Forgets what nobody fetched for two months. */
	override async alarm(): Promise<void> {
		const old = Date.now() - KEEP;
		this.ctx.storage.sql.exec("DELETE FROM ops WHERE am < ?", old);
		if ((this.ctx.storage.kv.get<number>("pc") ?? 0) < old) {
			this.ctx.storage.sql.exec("DELETE FROM stand");
			this.ctx.storage.sql.exec("DELETE FROM notizen");
			return;
		}
		await this.ctx.storage.setAlarm(Date.now() + DAY);
	}
	/** Stores entries from the phone. Sending the same id again changes nothing. */
	async add(items: Array<Item>): Promise<boolean> {
		const sql = this.ctx.storage.sql;
		const waiting = sql.exec<{ n: number }>("SELECT COUNT(*) AS n FROM ops").one().n;
		const unique = new Map<string, Item>();
		for (const i of items) {
			if (!unique.has(i.id)) {
				unique.set(i.id, i);
			}
		}
		if (unique.size === 0) {
			return true;
		}
		let fresh = 0;
		for (const id of unique.keys()) {
			const exists = sql
				.exec<{ n: number }>("SELECT 1 AS n FROM ops WHERE id = ? LIMIT 1", id)
				.toArray();
			if (exists.length === 0) {
				fresh += 1;
			}
		}
		if (waiting + fresh > MAX_WAITING) {
			return false;
		}
		const now = Date.now();
		for (const i of unique.values()) {
			sql.exec(
				"INSERT INTO ops (id, blob, am) VALUES (?, ?, ?) ON CONFLICT (id) DO NOTHING",
				i.id,
				i.blob,
				now,
			);
		}
		await this.tidy();
		return true;
	}
	private async tidy(): Promise<void> {
		if ((await this.ctx.storage.getAlarm()) === null) {
			await this.ctx.storage.setAlarm(Date.now() + DAY);
		}
	}
	/** For the PC: waiting entries and when the phone last looked, so the PC can hurry while it is open. */
	list(after: number): { items: Array<Row>; handy: number | null } {
		const items = this.ctx.storage.sql
			.exec<Row>("SELECT seq, id, blob FROM ops WHERE seq > ? ORDER BY seq LIMIT 50", after)
			.toArray();
		return { items, handy: this.ctx.storage.kv.get<number>("handy") ?? null };
	}
	/** The PC has written these into the notes. */
	remove(ids: Array<string>): void {
		for (const id of ids) {
			this.ctx.storage.sql.exec("DELETE FROM ops WHERE id = ?", id);
		}
	}
	async put(shelf: Shelf, blob: string): Promise<number> {
		this.ctx.storage.kv.put("pc", Date.now());
		await this.tidy();
		return this.ctx.storage.sql
			.exec<{ nr: number }>(
				`INSERT INTO ${shelf} (one, nr, blob) VALUES (1, 1, ?) ON CONFLICT (one) DO UPDATE SET nr = nr + 1, blob = excluded.blob RETURNING nr`,
				blob,
			)
			.one().nr;
	}
	get(shelf: Shelf): { nr: number; blob: string } | null {
		// every 20 seconds is precise enough and saves writes
		if (Date.now() - (this.ctx.storage.kv.get<number>("handy") ?? 0) > 20_000) {
			this.ctx.storage.kv.put("handy", Date.now());
		}
		return (
			this.ctx.storage.sql
				.exec<{ nr: number; blob: string }>(`SELECT nr, blob FROM ${shelf}`)
				.toArray()[0] ?? null
		);
	}
	/** Removes all stored entries, snapshots, and metadata from the relay. */
	async wipe(): Promise<void> {
		this.ctx.storage.sql.exec("DELETE FROM ops");
		this.ctx.storage.sql.exec("DELETE FROM stand");
		this.ctx.storage.sql.exec("DELETE FROM notizen");
		this.ctx.storage.kv.delete("pc");
		this.ctx.storage.kv.delete("handy");
		await this.ctx.storage.deleteAlarm();
	}
}

export function parseTokenHash(want: unknown): Uint8Array | null {
	if (typeof want !== "string" || !/^[0-9a-f]{64}$/i.test(want)) {
		return null;
	}
	return Uint8Array.from(want.match(/../g) ?? [], (h) => Number.parseInt(h, 16));
}

async function allowed(r: Request): Promise<boolean> {
	const exp = parseTokenHash(env.TOKEN_HASH);
	const token = /^Bearer (\S{20,200})$/.exec(r.headers.get("Authorization") ?? "")?.[1];
	if (!token || !exp) {
		return false;
	}
	const got = new Uint8Array(
		await crypto.subtle.digest("SHA-256", new TextEncoder().encode(token)),
	);
	return exp.length === got.length && crypto.subtle.timingSafeEqual(got, exp);
}

const API_HEADERS = {
	"Cache-Control": "no-store",
	"X-Content-Type-Options": "nosniff",
};
const json = (data: unknown, status = 200) => Response.json(data, { status, headers: API_HEADERS });
const text = (v: unknown, max: number): v is string =>
	typeof v === "string" && v.length > 0 && v.length <= max;
const bad = (why: string, status = 400) => json({ error: why }, status);

type Item = { id: string; blob: string };
type Body = { items?: Array<Item>; ids?: Array<string>; blob?: string };

const isItem = (i: unknown): i is Item =>
	typeof i === "object" &&
	i !== null &&
	"id" in i &&
	"blob" in i &&
	text(i.id, 64) &&
	text(i.blob, 20_000);

/** Reads the request body; whatever does not have the expected shape is left out. */
async function body(r: Request, max = MAX_BLOB): Promise<Body> {
	const cl = Number(r.headers.get("Content-Length") ?? 0);
	if (Number.isFinite(cl) && cl > 4_000_000) {
		return {};
	}
	try {
		const raw = await r.text();
		if (raw.length > 4_000_000) {
			return {};
		}
		const j: unknown = JSON.parse(raw);
		const out: Body = {};
		if (typeof j !== "object" || j === null) {
			return out;
		}
		if ("items" in j && Array.isArray(j.items) && j.items.length <= 50 && j.items.every(isItem)) {
			out.items = j.items;
		}
		if (
			"ids" in j &&
			Array.isArray(j.ids) &&
			j.ids.length <= 200 &&
			j.ids.every((i) => text(i, 64))
		) {
			out.ids = j.ids;
		}
		if ("blob" in j && text(j.blob, max)) {
			out.blob = j.blob;
		}
		return out;
	} catch {
		return {};
	}
}

export default {
	async fetch(r: Request): Promise<Response> {
		const u = new URL(r.url);
		if (u.pathname === "/" && r.method === "GET") {
			return page(r);
		}
		if (!u.pathname.startsWith("/v1/")) {
			return bad("not found", 404);
		}
		if (!(await allowed(r))) {
			return bad("not allowed", 401);
		}
		const box = exports.Box.getByName("one");
		switch (`${r.method} ${u.pathname}`) {
			case "GET /v1/ops": {
				const raw = u.searchParams.get("after");
				if (raw !== null && !/^\d+$/.test(raw)) {
					return bad("after");
				}
				const after = raw === null ? 0 : Number(raw);
				return Number.isSafeInteger(after) ? json(await box.list(after)) : bad("after");
			}
			case "POST /v1/ops": {
				const { items } = await body(r);
				if (!items) {
					return bad("items");
				}
				return (await box.add(items)) ? json({ ok: true }) : bad("full", 507);
			}
			case "POST /v1/ops/done": {
				const { ids } = await body(r);
				if (!ids) {
					return bad("ids");
				}
				await box.remove(ids);
				return json({ ok: true });
			}
			case "GET /v1/state":
			case "GET /v1/notes": {
				const s = await box.get(u.pathname === "/v1/notes" ? "notizen" : "stand");
				if (!s || String(s.nr) === u.searchParams.get("nr")) {
					return new Response(null, { status: 204, headers: API_HEADERS });
				}
				return json(s);
			}
			case "PUT /v1/state": {
				const { blob } = await body(r);
				return blob ? json({ nr: await box.put("stand", blob) }) : bad("blob");
			}
			case "PUT /v1/notes": {
				const { blob } = await body(r, MAX_NOTES);
				return blob ? json({ nr: await box.put("notizen", blob) }) : bad("blob");
			}
			case "DELETE /v1/all": {
				await box.wipe();
				return json({ ok: true });
			}
			default:
				return bad("not found", 404);
		}
	},
} satisfies ExportedHandler;
