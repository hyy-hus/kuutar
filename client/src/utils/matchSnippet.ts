/**
 * A short piece of a long text around the first case-insensitive match of a search, for
 * showing where a person's name or email was found (person data search).
 */
export interface MatchSnippet {
	/** Text before the match, already clipped */
	before: string;
	/** The match as it is written in the text; empty when the search was not found */
	match: string;
	/** Text after the match, already clipped */
	after: string;
	/** Text was cut off before `before` */
	clippedStart: boolean;
	/** Text was cut off after `after` */
	clippedEnd: boolean;
}

/**
 * Cuts `text` to about `radius` characters on each side of the first match of `query`,
 * case-insensitively and ignoring surrounding whitespace in the query. Without a match (the
 * server found it in a form this can't see, e.g. JSON-escaped), returns the start of the text.
 * Cuts snap to whitespace when one is near, so words are not split.
 */
export function matchSnippet(
	text: string,
	query: string,
	radius = 60,
): MatchSnippet {
	const needle = query.trim().toLocaleLowerCase();
	const index = needle ? text.toLocaleLowerCase().indexOf(needle) : -1;
	if (index < 0) {
		const end = snapEnd(text, Math.min(text.length, radius * 2));
		return {
			before: "",
			match: "",
			after: text.slice(0, end),
			clippedStart: false,
			clippedEnd: end < text.length,
		};
	}
	const matchEnd = index + needle.length;
	const start = snapStart(text, Math.max(0, index - radius), index);
	const end = snapEnd(text, Math.min(text.length, matchEnd + radius), matchEnd);
	return {
		before: text.slice(start, index),
		match: text.slice(index, matchEnd),
		after: text.slice(matchEnd, end),
		clippedStart: start > 0,
		clippedEnd: end < text.length,
	};
}

/** Moves a start cut forward to just after the next whitespace, if one comes before `limit` */
function snapStart(text: string, cut: number, limit = text.length): number {
	if (cut === 0) return 0;
	const space = text.slice(cut, limit).search(/\s/);
	return space < 0 ? cut : cut + space + 1;
}

/** Moves an end cut back to the last whitespace, if one comes after `limit` */
function snapEnd(text: string, cut: number, limit = 0): number {
	if (cut >= text.length) return text.length;
	const space = text.slice(limit, cut).search(/\s\S*$/);
	return space < 0 ? cut : limit + space;
}
