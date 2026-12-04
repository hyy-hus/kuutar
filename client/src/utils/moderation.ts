/**
 * Who may decide a reservation, mirroring the server: an admin, or a moderator of every one
 * of its resources. A reservation without resources is admin-only.
 */
export interface ModerationScope {
	isAdmin: boolean;
	/** Resources the user moderates (from `/users/me`) */
	moderatedIds: ReadonlySet<string>;
}

type WithOccurrences = {
	occurrences?: readonly { resource_id: string }[] | null;
};

export function canDecide(
	reservation: WithOccurrences,
	scope: ModerationScope,
): boolean {
	if (scope.isAdmin) return true;
	const ids = (reservation.occurrences ?? []).map((o) => o.resource_id);
	return ids.length > 0 && ids.every((id) => scope.moderatedIds.has(id));
}

/** Admins, and users who moderate at least one resource */
export function isStaff(scope: ModerationScope): boolean {
	return scope.isAdmin || scope.moderatedIds.size > 0;
}
