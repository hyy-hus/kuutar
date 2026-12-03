import { ChevronLeft, ChevronRight } from "lucide-react";
import { useTranslation } from "react-i18next";
import { Button } from "#/components/Button";
import { DateInput } from "#/components/DateInput";
import { Select } from "#/components/Select";
import { formatYYYYMMDD } from "#/utils/date";
import {
	PERIOD_MONTHS,
	type PeriodLength,
	type PeriodMonths,
	shiftPeriod,
	shiftWeek,
} from "#/utils/period";

interface PeriodNavigatorProps<L extends PeriodLength> {
	/** First day of the current period */
	start: Date;
	/** Current period length: months, or "week" */
	months: L;
	/** Lengths offered in the selector (default: 1, 3, 6 and 12 months) */
	lengths?: readonly L[];
	onChange: (next: { start_date?: string; months?: L }) => void;
}

/** Previous/next arrows, a start date picker and a period length selector; place inside `FilterBar` */
export function PeriodNavigator<L extends PeriodLength = PeriodMonths>({
	start,
	months,
	lengths = PERIOD_MONTHS as unknown as readonly L[],
	onChange,
}: PeriodNavigatorProps<L>) {
	const { t } = useTranslation();

	const shift = (direction: 1 | -1) =>
		months === "week"
			? shiftWeek(start, direction)
			: shiftPeriod(start, months as PeriodMonths, direction);

	const label = (length: PeriodLength) => {
		switch (length) {
			case "week":
				return t("1Viikko", "1 viikko");
			case 1:
				return t("1Kuukausi", "1 kuukausi");
			case 3:
				return t("3Kuukautta", "3 kuukautta");
			case 6:
				return t("6Kuukautta", "6 kuukautta");
			case 12:
				return t("1Vuosi", "1 vuosi");
		}
	};

	return (
		<>
			<div className="flex items-center gap-1">
				<Button
					variant="outline"
					size="iconSm"
					aria-label={t("edellinenJakso", "Edellinen jakso")}
					title={t("edellinenJakso", "Edellinen jakso")}
					onClick={() => onChange({ start_date: shift(-1) })}
				>
					<ChevronLeft size={16} />
				</Button>

				<DateInput
					size="sm"
					aria-label={t("jaksonAlku", "Jakson alku")}
					value={formatYYYYMMDD(start)}
					// The input value is already YYYY-MM-DD; valueAsDate would be UTC midnight
					onChange={(e) =>
						e.target.value && onChange({ start_date: e.target.value })
					}
					className="w-auto tabular-nums"
				/>

				<Button
					variant="outline"
					size="iconSm"
					aria-label={t("seuraavaJakso", "Seuraava jakso")}
					title={t("seuraavaJakso", "Seuraava jakso")}
					onClick={() => onChange({ start_date: shift(1) })}
				>
					<ChevronRight size={16} />
				</Button>
			</div>

			<Select
				size="sm"
				wrapperClassName="w-auto"
				aria-label={t("jaksonPituus", "Jakson pituus")}
				value={String(months)}
				onChange={(e) =>
					onChange({
						months: lengths.find((l) => String(l) === e.target.value),
					})
				}
			>
				{lengths.map((length) => (
					<option key={length} value={String(length)}>
						{label(length)}
					</option>
				))}
			</Select>
		</>
	);
}
