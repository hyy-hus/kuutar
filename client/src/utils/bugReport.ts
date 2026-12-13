import { type ErrorEntry, recentErrors } from "./errorLog";

const OPEN_EVENT = "kuutar:open-bug-report";

/** Asks the shell to open the bug report dialog (see `BugReportDialog`) */
export function openBugReportDialog() {
	window.dispatchEvent(new CustomEvent(OPEN_EVENT));
}

/** Calls `handler` whenever something asks for the dialog; returns the unsubscribe */
export function onOpenBugReportDialog(handler: () => void): () => void {
	window.addEventListener(OPEN_EVENT, handler);
	return () => window.removeEventListener(OPEN_EVENT, handler);
}

/** What a bug report tells the admins about where and how it was sent */
export interface BugReportContext {
	/** Page path with its query string */
	href: string;
	/** The page before it in this tab, if any */
	previousHref: string | null;
	title: string;
	locale: string;
	theme: "light" | "dark";
	/** `<width>x<height>` of the window */
	viewport: string;
	pixelRatio: number;
	online: boolean;
	clientVersion: string;
	clientCommit: string | null;
	serverVersion: string | null;
	recentErrors: ErrorEntry[];
}

interface ContextInput {
	href: string;
	previousHref: string | null;
	locale: string;
	serverVersion: string | null;
}

/** The context as the browser knows it right now */
export function buildBugReportContext(
	{ href, previousHref, locale, serverVersion }: ContextInput,
	env: {
		document: Pick<Document, "title"> & {
			documentElement: Pick<HTMLElement, "classList">;
		};
		window: Pick<Window, "innerWidth" | "innerHeight" | "devicePixelRatio">;
		navigator: Pick<Navigator, "onLine">;
	} = { document, window, navigator },
): BugReportContext {
	return {
		href,
		previousHref: previousHref && previousHref !== href ? previousHref : null,
		title: env.document.title,
		locale,
		theme: env.document.documentElement.classList.contains("dark")
			? "dark"
			: "light",
		viewport: `${env.window.innerWidth}x${env.window.innerHeight}`,
		pixelRatio: env.window.devicePixelRatio,
		online: env.navigator.onLine,
		clientVersion:
			typeof __APP_VERSION__ === "undefined" ? "dev" : __APP_VERSION__,
		clientCommit: typeof __APP_COMMIT__ === "undefined" ? null : __APP_COMMIT__,
		serverVersion,
		recentErrors: recentErrors(),
	};
}
