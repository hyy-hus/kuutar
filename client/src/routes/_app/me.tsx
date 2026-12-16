import { createFileRoute } from "@tanstack/react-router";
import { useTranslation } from "react-i18next";
import { Button } from "#/components/Button";
import { CalendarFeedSection } from "#/components/CalendarFeedSection";
import { FormLayout } from "#/components/FormLayout";
import { FormSection } from "#/components/FormSection";
import { PageHeader } from "#/components/PageHeader";
import { ProfileForm } from "#/components/ProfileForm";
import { SessionList } from "#/components/SessionList";
import { useAuth } from "#/hooks/useAuth";
import {
	useLogoutOtherSessions,
	useMySessions,
	useRevokeMySession,
} from "#/hooks/useSessions";
import { requireAuthGuard } from "#/utils/authGuard";

export const Route = createFileRoute("/_app/me")({
	beforeLoad: async ({ context }) => {
		await requireAuthGuard(context);
	},
	component: MePage,
});

function MePage() {
	const { t } = useTranslation();
	const { user } = useAuth();
	// An admin acting as this user can't change the login credentials or sessions
	const ownAccount = !user?.impersonator;
	const { data: sessions } = useMySessions({ enabled: ownAccount });
	const revokeSession = useRevokeMySession();
	const logoutOthers = useLogoutOtherSessions();

	if (!user) return null;

	return (
		<FormLayout>
			<PageHeader title={t("omatTiedot", "Omat tiedot")} />

			<ProfileForm
				submitLabel={t("tallennaMuutokset", "Tallenna muutokset")}
				withPassword
			/>

			{ownAccount && <CalendarFeedSection />}

			{ownAccount && (
				<FormSection title={t("istunnot", "Istunnot")}>
					<SessionList
						sessions={sessions ?? []}
						onRevoke={(sessionId) => revokeSession.mutate(sessionId)}
						disabled={revokeSession.isPending}
					/>
					{(sessions?.length ?? 0) > 1 && (
						<Button
							variant="outline"
							size="sm"
							disabled={logoutOthers.isPending}
							onClick={() => logoutOthers.mutate()}
						>
							{t("kirjauduUlosMuualta", "Kirjaudu ulos muilta laitteilta")}
						</Button>
					)}
				</FormSection>
			)}
		</FormLayout>
	);
}
