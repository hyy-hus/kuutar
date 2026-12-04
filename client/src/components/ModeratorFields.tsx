import { useTranslation } from "react-i18next";
import { GroupChecklist } from "#/components/GroupChecklist";
import { useGroups } from "#/hooks/useGroups";
import { useUsers } from "#/hooks/useUsers";

export interface ModeratorValue {
	userIds: string[];
	groupIds: string[];
}

interface ModeratorFieldsProps {
	value: ModeratorValue;
	onChange: (value: ModeratorValue) => void;
	/** Moderators of the resource's collection, who decide its reservations too */
	inherited?: ModeratorValue;
}

const labelClass = "text-sm font-medium text-stone-900 dark:text-stone-100";

/**
 * Picks the users and groups who decide a resource's or a collection's reservations: they
 * approve, reject, annotate and print them on Hyväksynnät and Aikataulu.
 */
export function ModeratorFields({
	value,
	onChange,
	inherited,
}: ModeratorFieldsProps) {
	const { t } = useTranslation();
	const { data: users, isLoading: loadingUsers } = useUsers();
	const { data: groups, isLoading: loadingGroups } = useGroups();
	// Admins decide everything already, so only ordinary users are offered
	const candidates = (users ?? [])
		.filter((u) => u.role !== "admin")
		.map((u) => ({ id: u.id, name: `${u.name} (${u.email})` }));

	const names = (ids: string[], list: { id: string; name: string }[]) =>
		ids.map((id) => list.find((x) => x.id === id)?.name).filter(Boolean);
	const inheritedNames = inherited
		? [
				...names(inherited.userIds, candidates),
				...names(inherited.groupIds, groups ?? []),
			]
		: [];

	return (
		<div className="space-y-4">
			{inheritedNames.length > 0 && (
				<p className="text-sm text-stone-600 dark:text-stone-400">
					{t("kokoelmanModeraattorit", "Kokoelman moderaattorit: {{names}}", {
						names: inheritedNames.join(", "),
					})}
				</p>
			)}
			<div className="space-y-1">
				<span className={labelClass}>
					{t("moderaattoritKayttajat", "Käyttäjät")}
				</span>
				<GroupChecklist
					groups={candidates}
					loading={loadingUsers}
					value={value.userIds}
					onChange={(userIds) => onChange({ ...value, userIds })}
					searchThreshold={0}
					searchLabel={t("haeKayttajia", "Hae käyttäjiä")}
				/>
			</div>
			<div className="space-y-1">
				<span className={labelClass}>
					{t("moderaattoritRyhmat", "Ryhmät (kaikki jäsenet)")}
				</span>
				<GroupChecklist
					groups={groups}
					loading={loadingGroups}
					value={value.groupIds}
					onChange={(groupIds) => onChange({ ...value, groupIds })}
				/>
			</div>
		</div>
	);
}
