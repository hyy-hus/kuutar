import { CheckCircle2, Loader2, RotateCcw } from "lucide-react";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { useDateFormatter } from "#/utils/date";
import { Button } from "./Button";
import { Textarea } from "./Textarea";

const MAX_NOTES_LENGTH = 5000;

export interface HandledControlsProps {
	handledAt: string | null | undefined;
	handledByName: string | null | undefined;
	adminNotes: string | null | undefined;
	pending: boolean;
	error: string | null;
	onChange: (update: { handled?: boolean; admin_notes?: string }) => void;
}

/**
 * "Mark handled / reopen" and admin notes for a feedback item: the same block on every
 * feedback detail page. Saving the notes keeps the handled state.
 */
export function HandledControls({
	handledAt,
	handledByName,
	adminNotes,
	pending,
	error,
	onChange,
}: HandledControlsProps) {
	const { t } = useTranslation();
	const { formatDateTime } = useDateFormatter();
	const [notes, setNotes] = useState(adminNotes ?? "");
	const notesId = useId();
	const notesChanged = notes.trim() !== (adminNotes ?? "");

	return (
		<section className="space-y-3 rounded-md border border-stone-300 bg-stone-50 p-4 dark:border-stone-700 dark:bg-stone-900">
			<h2 className="text-lg font-semibold">{t("kasittely", "Käsittely")}</h2>
			<p className="text-sm text-stone-700 dark:text-stone-300">
				{handledAt
					? handledByName
						? t(
								"kasiteltyAjallaNimella",
								"Merkitty käsitellyksi {{date}} ({{name}}).",
								{
									date: formatDateTime(handledAt),
									name: handledByName,
								},
							)
						: t("kasiteltyAjalla", "Merkitty käsitellyksi {{date}}.", {
								date: formatDateTime(handledAt),
							})
					: t("eiVielaKasitelty", "Ei vielä käsitelty.")}
			</p>
			<div className="space-y-1">
				<label htmlFor={notesId} className="text-sm font-medium">
					{t("yllapidonMuistiinpanot", "Ylläpidon muistiinpanot")}
				</label>
				<Textarea
					id={notesId}
					value={notes}
					onChange={(e) => setNotes(e.target.value)}
					maxLength={MAX_NOTES_LENGTH}
					rows={3}
				/>
				<p className="text-xs text-stone-600 dark:text-stone-400">
					{t(
						"muistiinpanotNakyvatVainYllapidolle",
						"Näkyvät vain ylläpidolle.",
					)}
				</p>
			</div>
			{error && (
				<p role="alert" className="text-xs text-red-600 dark:text-red-400">
					{error}
				</p>
			)}
			<div className="flex flex-wrap gap-2">
				{handledAt ? (
					<Button
						variant="outline"
						disabled={pending}
						onClick={() =>
							onChange({
								handled: false,
								...(notesChanged ? { admin_notes: notes } : {}),
							})
						}
					>
						<RotateCcw size={16} />
						<span>{t("avaaUudelleen", "Avaa uudelleen")}</span>
					</Button>
				) : (
					<Button
						disabled={pending}
						onClick={() =>
							onChange({
								handled: true,
								...(notesChanged ? { admin_notes: notes } : {}),
							})
						}
					>
						{pending ? (
							<Loader2 size={16} className="animate-spin" />
						) : (
							<CheckCircle2 size={16} />
						)}
						<span>{t("merkitseKasitellyksi", "Merkitse käsitellyksi")}</span>
					</Button>
				)}
				{notesChanged && (
					<Button
						variant="outline"
						disabled={pending}
						onClick={() => onChange({ admin_notes: notes })}
					>
						{t("tallennaMuistiinpanot", "Tallenna muistiinpanot")}
					</Button>
				)}
			</div>
		</section>
	);
}
