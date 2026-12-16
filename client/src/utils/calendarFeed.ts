/** The address of a personal calendar feed, for calendar apps that subscribe by URL */
export function calendarFeedUrl(apiBaseUrl: string, token: string): string {
	return `${apiBaseUrl.replace(/\/+$/, "")}/calendar/feeds/${encodeURIComponent(token)}.ics`;
}

/**
 * The same feed as a `webcal://` link, which opens the subscription dialog of the system's
 * calendar app. Only http(s) addresses have a webcal form; anything else comes back as is.
 */
export function webcalUrl(feedUrl: string): string {
	return feedUrl.replace(/^https?:\/\//, "webcal://");
}
