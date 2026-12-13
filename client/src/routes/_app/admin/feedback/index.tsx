import { createFileRoute, redirect } from "@tanstack/react-router";

export const Route = createFileRoute("/_app/admin/feedback/")({
	beforeLoad: () => {
		throw redirect({ to: "/admin/feedback/bugs", replace: true });
	},
});
