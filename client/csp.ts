import type { Plugin } from "vite";

/**
 * Builds the Content-Security-Policy for the built app. It is the main protection against
 * injected scripts, which could otherwise act with the signed-in user's tokens (#110).
 *
 * It is set as a meta tag because the S3 bucket serving the app cannot add headers, so
 * `frame-ancestors` (ignored in meta tags) is not available.
 */
export function contentSecurityPolicy(apiUrl: string | undefined): string {
	const api = apiUrl ? new URL(apiUrl).origin : null;
	const directives: Record<string, string[]> = {
		"default-src": ["'self'"],
		"script-src": ["'self'"],
		// Libraries and React's style props set inline styles
		"style-src": ["'self'", "'unsafe-inline'"],
		"img-src": ["'self'", "data:", "blob:"],
		"font-src": ["'self'", "data:"],
		"connect-src": [
			"'self'",
			...(api ? [api] : []),
			// Presigned contract PDF uploads and downloads (virtual-hosted bucket URLs)
			"https://s3.fr-par.scw.cloud",
			"https://*.s3.fr-par.scw.cloud",
		],
		"worker-src": ["'self'", "blob:"],
		// The merged contract PDF is printed from a blob: iframe
		"frame-src": ["'self'", "blob:"],
		"object-src": ["'none'"],
		"base-uri": ["'self'"],
		"form-action": ["'self'"],
	};
	return Object.entries(directives)
		.map(([name, values]) => `${name} ${values.join(" ")}`)
		.join("; ");
}

/**
 * Adds the policy to index.html in builds only: the dev server injects inline scripts
 * (React refresh) that it would block.
 */
export function cspPlugin(): Plugin {
	let policy = "";
	return {
		name: "kuutar-csp",
		apply: "build",
		configResolved(config) {
			policy = contentSecurityPolicy(config.env.VITE_API_URL);
		},
		transformIndexHtml() {
			return [
				{
					tag: "meta",
					attrs: { "http-equiv": "Content-Security-Policy", content: policy },
					injectTo: "head-prepend",
				},
			];
		},
	};
}
