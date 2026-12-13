/**
 * The last few errors this tab ran into: failed API calls and uncaught script errors. A bug
 * report attaches them so admins can see what went wrong without asking. Nothing personal is
 * kept: API paths are the OpenAPI templates (`/reservations/{id}`), never the real URL, and no
 * request or response bodies are recorded.
 */

export type ErrorEntry =
	| {
			kind: "api";
			method: string;
			/** OpenAPI path template, e.g. `/reservations/{id}` */
			path: string;
			/** HTTP status; 0 for a network error */
			status: number;
			/** ISO timestamp */
			at: string;
	  }
	| {
			kind: "script";
			message: string;
			/** First lines of the stack, when there is one */
			stack?: string;
			at: string;
	  };

export const MAX_ENTRIES = 10;
const MAX_MESSAGE_CHARS = 300;
const MAX_STACK_LINES = 5;

let entries: ErrorEntry[] = [];

function push(entry: ErrorEntry) {
	entries = [...entries, entry].slice(-MAX_ENTRIES);
}

export function recordApiError(
	method: string,
	path: string,
	status: number,
	now = new Date(),
) {
	push({
		kind: "api",
		method: method.toUpperCase(),
		// Templates have no query string, but be safe with anything else passed in
		path: path.split("?")[0],
		status,
		at: now.toISOString(),
	});
}

export function recordScriptError(error: unknown, now = new Date()) {
	const message =
		error instanceof Error
			? error.message
			: typeof error === "string"
				? error
				: String(error);
	const stack =
		error instanceof Error && error.stack
			? error.stack.split("\n").slice(0, MAX_STACK_LINES).join("\n")
			: undefined;
	push({
		kind: "script",
		message: message.slice(0, MAX_MESSAGE_CHARS),
		...(stack ? { stack } : {}),
		at: now.toISOString(),
	});
}

/** Oldest first */
export function recentErrors(): ErrorEntry[] {
	return [...entries];
}

export function clearErrorLog() {
	entries = [];
}

/** Records uncaught errors and unhandled promise rejections of this window */
export function listenForScriptErrors(target: Window = window) {
	target.addEventListener("error", (e) =>
		recordScriptError(e.error ?? e.message),
	);
	target.addEventListener("unhandledrejection", (e) =>
		recordScriptError(e.reason),
	);
}
