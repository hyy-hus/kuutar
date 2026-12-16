import { createFileRoute } from "@tanstack/react-router";
import { ChevronLeft, ChevronRight, Loader2, ScrollText } from "lucide-react";
import { useId, useMemo } from "react";
import { useTranslation } from "react-i18next";
import { AuditEventList } from "#/components/AuditEventList";
import { Button } from "#/components/Button";
import { Callout } from "#/components/Callout";
import { ToggleChip } from "#/components/Chip";
import { DateInput } from "#/components/DateInput";
import { EmptyState } from "#/components/EmptyState";
import { FilterBar } from "#/components/FilterBar";
import { PageContainer } from "#/components/PageContainer";
import { PageHeader } from "#/components/PageHeader";
import { Select } from "#/components/Select";
import { AUDIT_PAGE_SIZE, useAuditEvents } from "#/hooks/useAudit";
import { useUsers } from "#/hooks/useUsers";
import { requireAdminGuard } from "#/utils/authGuard";

interface AuditSearch {
	person?: string;
	type?: string;
	from?: string;
	to?: string;
	failed?: boolean;
	page?: number;
}

const DATE = /^\d{4}-\d{2}-\d{2}$/;
const str = (value: unknown) =>
	typeof value === "string" && value ? value : undefined;
const date = (value: unknown) =>
	typeof value === "string" && DATE.test(value) ? value : undefined;

export const Route = createFileRoute("/_app/admin/audit")({
	beforeLoad: async ({ context }) => {
		await requireAdminGuard(context);
	},
	validateSearch: (search: Record<string, unknown>): AuditSearch => {
		const page = Number(search.page);
		return {
			person: str(search.person),
			type: str(search.type),
			from: date(search.from),
			to: date(search.to),
			failed: search.failed === true || search.failed === "true" || undefined,
			page: Number.isInteger(page) && page > 1 ? page : undefined,
		};
	},
	component: AuditLogPage,
});

function AuditLogPage() {
	const { t } = useTranslation();
	const search = Route.useSearch();
	const navigate = Route.useNavigate();
	const page = search.page ?? 1;
	const { data, isLoading, isError, isFetching } = useAuditEvents({
		person: search.person,
		targetType: search.type,
		from: search.from,
		to: search.to,
		failed: search.failed,
		page,
	});
	const { data: users } = useUsers();
	const personId = useId();
	const typeId = useId();
	const fromId = useId();
	const toId = useId();

	const people = useMemo(
		() =>
			[...(users ?? [])].sort((a, b) =>
				(a.name || a.email).localeCompare(b.name || b.email),
			),
		[users],
	);
	// Filters start again from the first page
	const setFilter = (patch: Partial<AuditSearch>) =>
		navigate({
			search: (prev) => ({ ...prev, ...patch, page: undefined }),
			replace: true,
		});

	const types: [string, string][] = [
		["auth", t("kirjautuminen", "Kirjautuminen")],
		["users", t("kyttjt", "Käyttäjät")],
		["people", t("henkilot", "Henkilöt")],
		["reservations", t("varaukset", "Varaukset")],
		["resources", t("resurssit", "Resurssit")],
		["collections", t("kokoelmat", "Kokoelmat")],
		["groups", t("ryhmt", "Ryhmät")],
		["rounds", t("varauskierrokset", "Varauskierrokset")],
		["reservable-blocks", t("varausjaksot", "Varausjaksot")],
		["restrictions", t("rajoitukset", "Rajoitukset")],
		["feedback", t("palaute", "Palaute")],
		["settings", t("asetukset", "Asetukset")],
		["audit", t("tapahtumaloki", "Tapahtumaloki")],
		["privacy", t("henkilotiedot", "Henkilötiedot")],
	];
	const pages = data ? Math.max(1, Math.ceil(data.total / AUDIT_PAGE_SIZE)) : 1;
	const filtered = Boolean(
		search.person || search.type || search.from || search.to || search.failed,
	);
	const labelClass =
		"text-xs font-medium text-stone-600 dark:text-stone-400 whitespace-nowrap";

	return (
		<PageContainer width="wide">
			<PageHeader
				title={t("tapahtumaloki", "Tapahtumaloki")}
				subtitle={
					data &&
					t("tapahtumiaMaara", "{{count}} tapahtumaa", { count: data.total })
				}
			/>
			<p className="text-sm text-stone-600 dark:text-stone-400">
				{t(
					"tapahtumalokiKuvaus",
					"Muutokset, kirjautumiset ja henkilötietojen katselut tallennetaan vuodeksi. Lähetetyistä tiedoista tallennetaan vain kenttien nimet.",
				)}
			</p>

			<FilterBar>
				<label htmlFor={personId} className={labelClass}>
					{t("henkilo", "Henkilö")}
				</label>
				<Select
					id={personId}
					size="sm"
					wrapperClassName="w-auto max-w-64"
					value={search.person ?? ""}
					onChange={(e) => setFilter({ person: e.target.value || undefined })}
				>
					<option value="">{t("kaikki", "Kaikki")}</option>
					{people.map((user) => (
						<option key={user.id} value={user.id}>
							{user.name ? `${user.name} (${user.email})` : user.email}
						</option>
					))}
				</Select>
				<label htmlFor={typeId} className={labelClass}>
					{t("kohde", "Kohde")}
				</label>
				<Select
					id={typeId}
					size="sm"
					wrapperClassName="w-auto"
					value={search.type ?? ""}
					onChange={(e) => setFilter({ type: e.target.value || undefined })}
				>
					<option value="">{t("kaikki", "Kaikki")}</option>
					{types.map(([value, label]) => (
						<option key={value} value={value}>
							{label}
						</option>
					))}
				</Select>
				<label htmlFor={fromId} className={labelClass}>
					{t("alkaen", "Alkaen")}
				</label>
				<DateInput
					id={fromId}
					size="sm"
					className="w-auto"
					value={search.from ?? ""}
					onChange={(e) => setFilter({ from: e.target.value || undefined })}
				/>
				<label htmlFor={toId} className={labelClass}>
					{t("asti", "Asti")}
				</label>
				<DateInput
					id={toId}
					size="sm"
					className="w-auto"
					value={search.to ?? ""}
					onChange={(e) => setFilter({ to: e.target.value || undefined })}
				/>
				<ToggleChip
					selected={Boolean(search.failed)}
					onClick={() =>
						setFilter({ failed: search.failed ? undefined : true })
					}
				>
					{t("vainEpaonnistuneet", "Vain epäonnistuneet")}
				</ToggleChip>
			</FilterBar>

			{isLoading ? (
				<div className="flex items-center gap-2 py-8 text-stone-600 dark:text-stone-400">
					<Loader2 className="animate-spin" size={18} />
					<span>{t("ladataan", "Ladataan...")}</span>
				</div>
			) : isError || !data ? (
				<Callout variant="danger">
					{t(
						"tapahtumienHakuEpaonnistui",
						"Tapahtumien hakeminen epäonnistui.",
					)}
				</Callout>
			) : data.events.length === 0 ? (
				<EmptyState
					icon={ScrollText}
					title={
						filtered
							? t("eiHakutuloksia", "Ei hakutuloksia")
							: t("eiTapahtumia", "Ei tapahtumia")
					}
				/>
			) : (
				<>
					<AuditEventList events={data.events} />
					{pages > 1 && (
						<nav
							aria-label={t("sivut", "Sivut")}
							className="flex items-center justify-center gap-3"
						>
							<Button
								variant="outline"
								size="sm"
								disabled={page <= 1 || isFetching}
								onClick={() =>
									navigate({
										search: (prev) => ({
											...prev,
											page: page > 2 ? page - 1 : undefined,
										}),
									})
								}
							>
								<ChevronLeft size={14} aria-hidden="true" />
								{t("edellinen", "Edellinen")}
							</Button>
							<span className="text-sm tabular-nums text-stone-600 dark:text-stone-400">
								{t("sivuXY", "Sivu {{page}} / {{pages}}", { page, pages })}
							</span>
							<Button
								variant="outline"
								size="sm"
								disabled={page >= pages || isFetching}
								onClick={() =>
									navigate({ search: (prev) => ({ ...prev, page: page + 1 }) })
								}
							>
								{t("seuraava", "Seuraava")}
								<ChevronRight size={14} aria-hidden="true" />
							</Button>
						</nav>
					)}
				</>
			)}
		</PageContainer>
	);
}
