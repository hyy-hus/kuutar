/**
 * The message the API sent with an error response (`{ "error": "..." }`), or the fallback when
 * the response has none, e.g. a network failure or an unexpected body.
 */
export function apiErrorMessage(error: unknown, fallback: string): string {
	if (typeof error === "object" && error !== null && "error" in error) {
		const message = (error as { error: unknown }).error;
		if (typeof message === "string" && message.trim()) return message;
	}
	return fallback;
}
