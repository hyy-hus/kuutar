import { createFileRoute, redirect } from "@tanstack/react-router";
import { requireStaffGuard } from "#/utils/authGuard";

export const Route = createFileRoute("/_app/admin/feedback/")({
	beforeLoad: async ({ context }) => {
		const user = await requireStaffGuard(context);
		// Moderators only have the booking feedback
		throw redirect({
			to:
				user.role === "admin"
					? "/admin/feedback/bugs"
					: "/admin/feedback/reservations",
			replace: true,
		});
	},
});
