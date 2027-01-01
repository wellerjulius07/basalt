import { runDurableObjectAlarm, runInDurableObject } from "cloudflare:test";
import { exports as workerExports } from "cloudflare:workers";
import { describe, expect, it } from "vite-plus/test";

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
});
