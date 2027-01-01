// Opened by the QR code. The key sits behind the # of the address, so the browser never sends it to the server.
type Lang = "de" | "en";

const COPY: Record<
	Lang,
	{ title: string; intro: string; download: string; connect: string; missing: string }
> = {
	de: {
		title: "Basalt verbinden",
		intro:
			"Lade zuerst die App und installiere sie. Komm dann auf diese Seite zurück und verbinde sie mit deinem PC.",
		download: "1. App laden",
		connect: "2. Mit dem PC verbinden",
		missing: "Öffne diese Seite über den QR-Code in Basalt am PC.",
	},
	en: {
		title: "Connect Basalt",
		intro:
			"Download and install the Android app first, then return to this page to connect it to your PC.",
		download: "1. Download app",
		connect: "2. Connect to PC",
		missing: "Open this page via the QR code in Basalt on your PC.",
	},
};

export function pickLang(r?: Request): Lang {
	if (!r) {
		return "en";
	}
	const param = new URL(r.url).searchParams.get("lang")?.toLowerCase();
	if (param === "de" || param === "en") {
		return param;
	}
	const header = r.headers.get("Accept-Language") ?? "";
	const ranked = header
		.split(",")
		.map((part, index) => {
			const [rawTag, ...params] = part.trim().split(";");
			const tag = (rawTag ?? "").trim().toLowerCase().split("-")[0] ?? "";
			const qParam = params.find((p) => p.trim().toLowerCase().startsWith("q="));
			const q = qParam ? Number.parseFloat(qParam.trim().slice(2)) : 1;
			return { tag, q: Number.isFinite(q) ? q : 0, index };
		})
		.filter((e) => (e.tag === "de" || e.tag === "en") && e.q > 0)
		.sort((a, b) => b.q - a.q || a.index - b.index);
	return ranked[0]?.tag === "de" ? "de" : "en";
}

function render(lang: Lang): string {
	const c = COPY[lang];
	const missing = JSON.stringify(c.missing);
	return `<!doctype html><html lang="${lang}"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><meta name="robots" content="noindex"><title>${c.title}</title>
<style>[hidden]{display:none!important}body{margin:0;background:#05060b;color:#e9ecf5;font:17px/1.5 system-ui,sans-serif;display:grid;place-items:center;min-height:100vh}main{max-width:24rem;padding:2rem}h1{font-size:1.7rem;margin:0 0 .4rem}p{color:#8d94aa;margin:.4rem 0 1.4rem}a{display:block;text-align:center;border-radius:999px;padding:.9rem;margin:.7rem 0;text-decoration:none;font-weight:600;border:1px solid #232838;color:#e9ecf5}a.go{background:#ffb46b;color:#1a0f04;border:0}</style>
<main><h1>Basalt</h1><p id="t">${c.intro}</p><a href="/basalt.apk">${c.download}</a><a class="go" id="go" hidden>${c.connect}</a></main>
<script>
const k=location.hash.slice(1);
if(/^[A-Za-z0-9_-]{43}$/.test(k)){const g=document.getElementById("go");g.hidden=false;
g.href="intent://verbinden?s="+encodeURIComponent(location.origin)+"&k="+k+"#Intent;scheme=basalt;package=de.basalt.handy;S.browser_fallback_url="+encodeURIComponent(location.origin+"/basalt.apk")+";end"}
else document.getElementById("t").textContent=${missing};
</script></html>`;
}

export const page = (r?: Request) =>
	new Response(render(pickLang(r)), {
		headers: {
			"Content-Type": "text/html; charset=utf-8",
			"Content-Security-Policy":
				"default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'",
			"Referrer-Policy": "no-referrer",
			"Cache-Control": "no-store",
			Vary: "Accept-Language",
			"X-Content-Type-Options": "nosniff",
		},
	});
