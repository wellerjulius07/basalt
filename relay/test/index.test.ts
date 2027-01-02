import { runDurableObjectAlarm, runInDurableObject } from "cloudflare:test";
import { exports as workerExports } from "cloudflare:workers";
import { describe, expect, it } from "vite-plus/test";
import { parseTokenHash } from "../src/index";

// matches BASALT_TOKEN_HASH in package.json's test script
const TOKEN = "test-token-test-token-test-token";
const call = (method: string, path: string, body?: unknown, token = TOKEN) =>
	workerExports.default.fetch(`https://x.test${path}`, {
		method,
		headers: { Authorization: `Bearer ${token}` },
		body: body === undefined ? null : JSON.stringify(body),
	});

describe("relay", () => {
	it("lets nobody in without the token", async () => {
		for (const t of ["", "wrong-token-wrong-token-wrong", `${TOKEN}x`]) {
			expect((await call("GET", "/v1/ops", undefined, t)).status).toBe(401);
		}
		expect((await workerExports.default.fetch("https://x.test/v1/state")).status).toBe(401);
		expect(
			(await workerExports.default.fetch("https://x.test/")).headers.get("Content-Security-Policy"),
		).toContain("default-src 'none'");
	});
	it("keeps entries in order, once each, until the PC is done", async () => {
		const items = ["a", "b", "c"].map((id) => ({ id, blob: `blob-${id}` }));
		expect((await call("POST", "/v1/ops", { items })).status).toBe(200);
		await call("POST", "/v1/ops", { items: [{ id: "b", blob: "other" }] });
		const got = await (
			await call("GET", "/v1/ops")
		).json<{ items: Array<{ seq: number; id: string; blob: string }> }>();
		expect(got.items.map((i) => [i.id, i.blob])).toEqual([
			["a", "blob-a"],
			["b", "blob-b"],
			["c", "blob-c"],
		]);
		const after = await (
			await call("GET", `/v1/ops?after=${got.items[1]?.seq}`)
		).json<{ items: Array<unknown> }>();
		expect(after.items.length).toBe(1);
		await call("POST", "/v1/ops/done", { ids: ["a", "c", "unknown"] });
		expect(
			(await (await call("GET", "/v1/ops")).json<{ items: Array<{ id: string }> }>()).items.map(
				(i) => i.id,
			),
		).toEqual(["b"]);
	});
	it("serves only the newest state", async () => {
		expect((await call("GET", "/v1/state")).status).toBe(204);
		await call("PUT", "/v1/state", { blob: "one" });
		const { nr } = await (await call("PUT", "/v1/state", { blob: "two" })).json<{ nr: number }>();
		expect(await (await call("GET", "/v1/state?nr=0")).json()).toEqual({ nr, blob: "two" });
		expect((await call("GET", `/v1/state?nr=${nr}`)).status).toBe(204);
	});
	it("tells the PC when the phone is open and forgets old entries", async () => {
		const box = workerExports.Box.getByName("old");
		await box.add([{ id: "a", blob: "x" }]);
		expect(box).toBeDefined();
		await box.get("stand");
		const seen = (await box.list(0)).handy ?? 0;
		expect(Date.now() - seen).toBeLessThan(5000);
		await runInDurableObject(box, (_, ctx) => {
			ctx.storage.sql.exec("UPDATE ops SET am = 1");
		});
		await box.put("stand", "state");
		expect(await runDurableObjectAlarm(box)).toBe(true);
		expect((await box.list(0)).items).toEqual([]);
		expect(await box.get("stand")).toEqual({ nr: 1, blob: "state" });
	});
	it("keeps notes apart from the state and takes more of them", async () => {
		const big = "n".repeat(1_500_000);
		expect((await call("PUT", "/v1/state", { blob: big })).status).toBe(400);
		const { nr } = await (await call("PUT", "/v1/notes", { blob: big })).json<{ nr: number }>();
		const got = await (await call("GET", "/v1/notes?nr=0")).json<{ nr: number; blob: string }>();
		expect([got.nr, got.blob.length]).toEqual([nr, big.length]);
		expect((await call("GET", `/v1/notes?nr=${nr}`)).status).toBe(204);
		expect((await call("PUT", "/v1/notes", { blob: "x".repeat(1_900_000) })).status).toBe(400);
	});
	it("refuses nonsense", async () => {
		for (const b of [
			{},
			{ items: [{ id: "x" }] },
			{ items: [{ id: "", blob: "x" }] },
			{ items: [{ id: "x", blob: "y".repeat(20_001) }] },
		]) {
			expect((await call("POST", "/v1/ops", b)).status).toBe(400);
		}
		expect((await call("PUT", "/v1/state", { blob: 5 })).status).toBe(400);
		expect((await call("GET", "/v1/ops?after=x")).status).toBe(400);
		expect((await call("DELETE", "/v1/ops")).status).toBe(404);
	});
	it("rejects malformed or missing TOKEN_HASH values", () => {
		expect(parseTokenHash(undefined)).toBeNull();
		expect(parseTokenHash("")).toBeNull();
		expect(parseTokenHash("short")).toBeNull();
		expect(parseTokenHash("z".repeat(64))).toBeNull();
		expect(parseTokenHash("0".repeat(63) + "g")).toBeNull();
		const valid = parseTokenHash(
			"a70d2e17b6602c47ea51a4e13c146038903fd03f88d00aa68d0c870f11897580",
		);
		expect(valid).toBeInstanceOf(Uint8Array);
		expect(valid?.length).toBe(32);
		expect(valid?.[0]).toBe(0xa7);
	});
	it("allows idempotent retries when the queue is full while rejecting new items", async () => {
		const box = workerExports.Box.getByName("full");
		await runInDurableObject(box, (_, ctx) => {
			for (let i = 0; i < 1000; i++) {
				ctx.storage.sql.exec("INSERT INTO ops (id, blob, am) VALUES (?, ?, ?)", `id-${i}`, "b", 1);
			}
		});
		expect(await box.add([{ id: "id-0", blob: "retry" }])).toBe(true);
		expect(
			await box.add([
				{ id: "id-1", blob: "retry" },
				{ id: "id-1", blob: "retry-dup" },
			]),
		).toBe(true);
		expect(await box.add([{ id: "id-new", blob: "overflow" }])).toBe(false);
	});
	it("wipes all stored state on authenticated DELETE /v1/all", async () => {
		expect(
			(await call("DELETE", "/v1/all", undefined, "wrong-token-wrong-token-wrong")).status,
		).toBe(401);
		await call("POST", "/v1/ops", { items: [{ id: "w1", blob: "b1" }] });
		await call("PUT", "/v1/state", { blob: "state-blob" });
		await call("PUT", "/v1/notes", { blob: "notes-blob" });
		expect((await call("GET", "/v1/state")).status).toBe(200);
		expect((await call("GET", "/v1/notes")).status).toBe(200);

		const res = await call("DELETE", "/v1/all");
		expect(res.status).toBe(200);
		expect(await res.json()).toEqual({ ok: true });

		const ops = await (
			await call("GET", "/v1/ops")
		).json<{ items: Array<unknown>; handy: number | null }>();
		expect(ops).toEqual({ items: [], handy: null });
		expect((await call("GET", "/v1/state")).status).toBe(204);
		expect((await call("GET", "/v1/notes")).status).toBe(204);
	});
	it("serves localized pairing page based on Accept-Language and ?lang override", async () => {
		const enRes = await workerExports.default.fetch("https://x.test/", {
			headers: { "Accept-Language": "en-US,en;q=0.9,de;q=0.5" },
		});
		expect(enRes.headers.get("Vary")).toBe("Accept-Language");
		expect(enRes.headers.get("X-Content-Type-Options")).toBe("nosniff");
		expect(enRes.headers.get("Content-Security-Policy")).toContain("default-src 'none'");
		const enHtml = await enRes.text();
		expect(enHtml).toContain('<html lang="en">');
		expect(enHtml).toContain("1. Download app");

		const deRes = await workerExports.default.fetch("https://x.test/", {
			headers: { "Accept-Language": "de-DE,de;q=0.9,en;q=0.8" },
		});
		const deHtml = await deRes.text();
		expect(deHtml).toContain('<html lang="de">');
		expect(deHtml).toContain("1. App laden");

		const overrideRes = await workerExports.default.fetch("https://x.test/?lang=de", {
			headers: { "Accept-Language": "en-US,en;q=0.9" },
		});
		expect(await overrideRes.text()).toContain('<html lang="de">');
	});
	it("enforces strict ?after=, body size cap without Content-Length, no-store headers, and empty-batch guard", async () => {
		for (const q of ["?after=-1", "?after=", "?after=1.5", "?after=abc"]) {
			const res = await call("GET", `/v1/ops${q}`);
			expect(res.status).toBe(400);
			expect(res.headers.get("Cache-Control")).toBe("no-store");
			expect(res.headers.get("X-Content-Type-Options")).toBe("nosniff");
		}
		const empty204 = await call("GET", "/v1/state");
		expect(empty204.status).toBe(204);
		expect(empty204.headers.get("Cache-Control")).toBe("no-store");
		expect(empty204.headers.get("X-Content-Type-Options")).toBe("nosniff");

		// Oversized body without Content-Length must still be rejected
		const huge = JSON.stringify({ blob: "a".repeat(4_000_010) });
		const bigRes = await workerExports.default.fetch("https://x.test/v1/notes", {
			method: "PUT",
			headers: { Authorization: `Bearer ${TOKEN}` },
			body: huge,
		});
		expect(bigRes.status).toBe(400);

		// Empty items batch must not schedule an alarm
		const freshBox = workerExports.Box.getByName("empty-batch");
		expect(await freshBox.add([])).toBe(true);
		const alarm = await runInDurableObject(freshBox, (_, ctx) => ctx.storage.getAlarm());
		expect(alarm).toBeNull();
	});
});
