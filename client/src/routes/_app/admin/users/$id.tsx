import { createFileRoute, Link, useNavigate } from "@tanstack/react-router";
import {
	ClipboardCheck,
	MailX,
	ScrollText,
	Shield,
	ShieldAlert,
	Trash2,
	UserSearch,
	VenetianMask,
} from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { BackLink } from "#/components/BackLink";
import { Button } from "#/components/Button";
import { Callout } from "#/components/Callout";
import { Chip } from "#/components/Chip";
import { DetailLayout } from "#/components/DetailLayout";
import { LANGUAGE_LABELS } from "#/components/LanguageSelect";
import { SessionList } from "#/components/SessionList";
import { StatusChip } from "#/components/StatusChip";
import { useImpersonation } from "#/hooks/useAuth";
import { useEmailBlocks } from "#/hooks/useEmailDelivery";
import { useGroups } from "#/hooks/useGroups";
import {
	useRevokeAllUserSessions,
	useRevokeUserSession,
	useUserSessions,
} from "#/hooks/useSessions";
import {
	useDeleteUser,
	useRequestProfileReview,
	useUser,
} from "#/hooks/useUsers";
import { requireAdminGuard } from "#/utils/authGuard";
import { useDateFormatter } from "#/utils/date";

export const Route = createFileRoute("/_app/admin/users/$id")({
	beforeLoad: async ({ context }) => {
		await requireAdminGuard(context);
	},
	component: ViewUserPage,
});

function ViewUserPage() {
	const { t } = useTranslation();
	const { id } = Route.useParams();
	const navigate = useNavigate();
	const { data: user, isLoading, isError } = useUser(id);
	const { data: allGroups } = useGroups();
	const userGroups = (allGroups ?? []).filter((g) =>
		user?.group_ids.includes(g.id),
	);
	const deleteUser = useDeleteUser();
	const requestReview = useRequestProfileReview();
	const { formatDateOnly } = useDateFormatter();
	const { data: sessions } = useUserSessions(id);
	const revokeSession = useRevokeUserSession(id);
	const revokeAllSessions = useRevokeAllUserSessions(id);
	const impersonation = useImpersonation();
	const { data: emailBlocks } = useEmailBlocks();
	const [impersonating, setImpersonating] = useState(false);
	const [impersonateError, setImpersonateError] = useState<string | null>(null);

	if (isLoading)
		return (
			<p className="text-sm text-stone-600 dark:text-stone-400">
				{t("ladataanKyttj", "Ladataan käyttäjää...")}
			</p>
		);
	if (isError || !user)
		return (
			<p className="text-sm text-red-600 dark:text-red-400">
				{t("kyttjEiLytynyt", "Käyttäjää ei löytynyt.")}
			</p>
		);

	const handleDelete = async () => {
		if (
			confirm(
				t(
					"vahvistaKayttajanPoisto",
					"Haluatko varmasti poistaa tämän käyttäjän?",
				),
			)
		) {
			await deleteUser.mutateAsync(id);
			navigate({ to: "/admin/users" });
		}
	};

	const handleRevokeAllSessions = async () => {
		if (
			confirm(
				t(
					"haluatkoVarmastiPttKaikkiTmnKyttjnAktiivisetIstunnot",
					"Haluatko varmasti päättää kaikki tämän käyttäjän aktiiviset istunnot?",
				),
			)
		) {
			await revokeAllSessions.mutateAsync();
		}
	};

	const handleImpersonate = async () => {
		if (
			!confirm(
				t(
					"vahvistaKayttajanaToimiminen",
					"Siirryt käyttäjän {{name}} istuntoon enintään tunniksi. Kaikki mitä teet, kuten varaukset ja peruutukset, tehdään oikeasti hänen nimissään, ja sähköposti-ilmoitukset menevät hänelle. Jatketaanko?",
					{ name: user.name || user.email },
				),
			)
		) {
			return;
		}
		setImpersonateError(null);
		setImpersonating(true);
		try {
			await impersonation.start(user.id);
		} catch (e) {
			setImpersonateError((e as Error).message);
			setImpersonating(false);
		}
	};

	const hasSessions = (sessions?.length ?? 0) > 0;
	const emailBlocked = (emailBlocks ?? []).some(
		(block) => block.email === user.email.toLowerCase(),
	);

	return (
		<DetailLayout
			back={
				<BackLink to="/admin/users">
					{t("takaisinKyttjiin", "Takaisin käyttäjiin")}
				</BackLink>
			}
			title={user.name || user.email}
			subtitle={user.name ? user.email : undefined}
			status={
				user.role === "admin" || emailBlocked ? (
					<>
						{user.role === "admin" && (
							<StatusChip variant="info" icon={Shield}>
								{t("admin", "Ylläpitäjä")}
							</StatusChip>
						)}
						{emailBlocked && (
							<StatusChip variant="danger" icon={MailX}>
								{t("sahkopostiEiToimi", "Sähköposti ei toimi")}
							</StatusChip>
						)}
					</>
				) : undefined
			}
			actions={
				<>
					{user.role !== "admin" && (
						<Button
							variant="outline"
							onClick={handleImpersonate}
							disabled={impersonating}
						>
							<VenetianMask size={16} aria-hidden="true" />
							<span>{t("toimiKayttajana", "Toimi käyttäjänä")}</span>
						</Button>
					)}
					<Button variant="outline" asChild>
						<Link to="/admin/audit" search={{ person: user.id }}>
							<ScrollText size={16} aria-hidden="true" />
							<span>{t("naytaTapahtumat", "Näytä tapahtumat")}</span>
						</Link>
					</Button>
					<Button variant="outline" asChild>
						<Link to="/admin/privacy/$id" params={{ id: user.id }}>
							<UserSearch size={16} aria-hidden="true" />
							<span>{t("naytaHenkilotiedot", "Näytä henkilötiedot")}</span>
						</Link>
					</Button>
					<Button variant="outline" asChild>
						<Link to="/admin/users/edit/$id" params={{ id: user.id }}>
							{t("muokkaa", "Muokkaa")}
						</Link>
					</Button>
				</>
			}
			dangerZone={
				<Button
					variant="danger-outline"
					onClick={handleDelete}
					disabled={deleteUser.isPending}
				>
					<Trash2 size={16} />
					<span>{t("poistaKyttj", "Poista käyttäjä")}</span>
				</Button>
			}
			technical={{
				id: user.id,
				createdAt: user.created_at,
				updatedAt: user.updated_at,
			}}
		>
			{impersonateError && (
				<Callout variant="danger">{impersonateError}</Callout>
			)}
			<section className="space-y-3 rounded-md border border-stone-300 bg-stone-50 p-4 dark:border-stone-700 dark:bg-stone-900">
				<h2 className="text-lg font-semibold">
					{t("kayttajanTiedot", "Tiedot")}
				</h2>
				<dl className="grid grid-cols-[auto_1fr] gap-x-6 gap-y-2 text-sm">
					<dt className="text-stone-600 dark:text-stone-400">
						{t("ryhmat", "Ryhmät")}
					</dt>
					<dd className="flex flex-wrap gap-1">
						{userGroups.length > 0
							? userGroups.map((group) => (
									<Link
										key={group.id}
										to="/admin/groups/$id"
										params={{ id: group.id }}
										className="focus-ring rounded-sm"
									>
										<Chip>{group.name}</Chip>
									</Link>
								))
							: t("eiRyhmaa", "Ei ryhmää")}
					</dd>
					<dt className="text-stone-600 dark:text-stone-400">
						{t("kieli", "Kieli")}
					</dt>
					<dd>{LANGUAGE_LABELS[user.language] ?? user.language}</dd>
					<dt className="text-stone-600 dark:text-stone-400">
						{t("rooli", "Rooli")}
					</dt>
					<dd>
						{user.role === "admin"
							? t("admin", "Ylläpitäjä")
							: t("kyttj", "Käyttäjä")}
					</dd>
					<dt className="text-stone-600 dark:text-stone-400">
						{t("tiedotTarkistettu", "Tiedot tarkistettu")}
					</dt>
					<dd>
						{user.profile_reviewed_at
							? formatDateOnly(user.profile_reviewed_at)
							: t("eiTarkistettu", "Ei tarkistettu")}
					</dd>
					<dt className="text-stone-600 dark:text-stone-400">
						{t("viimeksiKirjautunut", "Viimeksi kirjautunut")}
					</dt>
					<dd>{formatDateOnly(user.last_seen_at)}</dd>
					<dt className="text-stone-600 dark:text-stone-400">
						{t("poisKaytostaSahkopostit", "Pois käytöstä")}
					</dt>
					<dd>
						{[
							!user.email_reminders &&
								t("muistutuksetSahkopostiin", "Muistutukset"),
							!user.email_feedback_requests &&
								t("palautepyynnotSahkopostiin", "Palautepyynnöt"),
							!user.email_contact_copies &&
								t("kopiotYhteyshenkilona", "Kopiot yhteyshenkilönä"),
						]
							.filter(Boolean)
							.join(", ") ||
							t("kaikkiSahkopostitKaytossa", "Kaikki sähköpostit käytössä")}
					</dd>
				</dl>
				{user.profile_reviewed_at && (
					<Button
						variant="outline"
						size="sm"
						onClick={() => requestReview.mutate(user.id)}
						disabled={requestReview.isPending}
					>
						<ClipboardCheck size={16} aria-hidden="true" />
						<span>
							{t("pyydaTarkistamaanUudelleen", "Pyydä tarkistamaan tiedot")}
						</span>
					</Button>
				)}
				{requestReview.error && (
					<Callout variant="danger">{requestReview.error.message}</Callout>
				)}
			</section>

			<section className="space-y-3 rounded-md border border-stone-300 bg-stone-50 p-4 dark:border-stone-700 dark:bg-stone-900">
				<h2 className="text-lg font-semibold">
					{t("aktiivisetIstunnot", "Aktiiviset istunnot")}
				</h2>
				<SessionList
					sessions={sessions ?? []}
					onRevoke={(sessionId) => revokeSession.mutate(sessionId)}
					disabled={revokeSession.isPending}
				/>
				{hasSessions && (
					<Button
						variant="outline"
						size="sm"
						onClick={handleRevokeAllSessions}
						disabled={revokeAllSessions.isPending}
					>
						<ShieldAlert size={16} />
						<span>{t("mittiKaikkiIstunnot", "Mitätöi kaikki istunnot")}</span>
					</Button>
				)}
			</section>
		</DetailLayout>
	);
}
