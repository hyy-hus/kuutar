import { matchSnippet } from "#/utils/matchSnippet";

interface MatchSnippetProps {
	/** The whole stored text */
	text: string;
	/** What was searched for */
	query: string;
	/** Characters shown on each side of the match */
	radius?: number;
}

/** A piece of a stored text around the searched words, with the match highlighted */
export function MatchSnippet({ text, query, radius }: MatchSnippetProps) {
	const snippet = matchSnippet(text, query, radius);
	return (
		<span className="wrap-break-word whitespace-pre-line">
			{snippet.clippedStart && "… "}
			{snippet.before}
			{snippet.match && (
				<mark className="rounded-sm bg-amber-200 px-0.5 text-stone-900 dark:bg-amber-700/60 dark:text-stone-100">
					{snippet.match}
				</mark>
			)}
			{snippet.after}
			{snippet.clippedEnd && " …"}
		</span>
	);
}
