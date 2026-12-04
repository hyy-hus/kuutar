import type { QueryClient } from "@tanstack/react-query";
import { redirect } from "@tanstack/react-router";
import { openAuthDialog } from "#/api/client";
import { authKeys, fetchMe } from "#/hooks/useAuth";

export async function requireAuthGuard(context: {
	queryClient: QueryClient;
	user?: Awaited<ReturnType<typeof fetchMe>>;
}) {
	let user = context.user;

	if (!user) {
		try {
			user = await context.queryClient.fetchQuery({
				queryKey: authKeys.me(),
				queryFn: fetchMe,
				staleTime: 1000 * 60 * 5,
			});
		} catch {
			user = null;
		}
	}

	if (!user) {
		openAuthDialog();

		throw redirect({
			to: "/",
			replace: true,
		});
	}

	return user;
}

export async function requireAdminGuard(
	context: Parameters<typeof requireAuthGuard>[0],
) {
	const user = await requireAuthGuard(context);

	if (user.role !== "admin") {
		throw redirect({
			to: "/",
			replace: true,
		});
	}

	return user;
}

/** Admins and moderators: the pages for deciding and printing reservations */
export async function requireStaffGuard(
	context: Parameters<typeof requireAuthGuard>[0],
) {
	const user = await requireAuthGuard(context);

	if (user.role !== "admin" && user.moderated_resource_ids.length === 0) {
		throw redirect({
			to: "/",
			replace: true,
		});
	}

	return user;
}
