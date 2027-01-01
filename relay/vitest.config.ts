import { cloudflareTest } from "@cloudflare/vitest-plugin";
import { defineConfig } from "vite-plus";

process.env.BASALT_TOKEN_HASH ??=
	"a70d2e17b6602c47ea51a4e13c146038903fd03f88d00aa68d0c870f11897580";

export default defineConfig({
	plugins: [cloudflareTest({ config: true })],
});
