import { bindings, defineConfig, exports } from "cf/config";
import * as entrypoint from "./src/index.ts" with { type: "cf-worker" };

declare const process: { env: Record<string, string | undefined> };
// SHA-256 of the access token. `basalt --sync-hash` prints it; the token itself never leaves the devices.
const hash = process.env.BASALT_TOKEN_HASH ?? "";

export default defineConfig({
	worker: {
		name: "basalt-sync",
		compatibilityDate: "2026-12-17",
		entrypoint,
		exports: { Box: exports.durableObject({ storage: "sqlite" }) },
		env: {
			TOKEN_HASH: bindings.text<string>(hash),
		},
	},
});
