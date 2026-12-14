import { createFileRoute, useNavigate } from "@tanstack/react-router";
import { useTranslation } from "react-i18next";
import { BackLink } from "#/components/BackLink";
import { FormLayout } from "#/components/FormLayout";
import { PageHeader } from "#/components/PageHeader";
import {
	ResourceForm,
	type ResourceFormValues,
} from "#/components/ResourceForm";
import { useContracts } from "#/hooks/useContracts";
import { useModerators } from "#/hooks/useModerators";
import { useResource, useUpdateResource } from "#/hooks/useResorces";
import { requireAdminGuard } from "#/utils/authGuard";

export const Route = createFileRoute("/_app/resources/edit/$id")({
	beforeLoad: async ({ context }) => {
		await requireAdminGuard(context);
	},
	component: EditResourcePage,
});

function EditResourcePage() {
	const { t } = useTranslation();
	const { id: resourceId } = Route.useParams();
	const navigate = useNavigate();

	const { data: resource, isLoading: loadingResource } =
		useResource(resourceId);

	// Fetch ONLY contracts bound to this specific resource
	const { data: resourceContracts, isLoading: loadingContracts } = useContracts(
		{
			resource_id: resourceId,
			active_only: true,
		},
	);

	const { data: moderators, isLoading: loadingModerators } = useModerators({
		kind: "resource",
		id: resourceId,
	});

	const updateResource = useUpdateResource();

	if (loadingResource || loadingContracts || loadingModerators) {
		return (
			<p className="text-sm text-stone-600 dark:text-stone-400">
				{t("ladataanResurssia", "Ladataan resurssia...")}
			</p>
		);
	}

	if (!resource) {
		return (
			<p className="text-sm text-stone-600 dark:text-stone-400">
				{t("resurssiaEiLytynyt", "Resurssia ei löytynyt.")}
			</p>
		);
	}

	// Filter out global contracts to get only explicitly linked contract IDs
	const initialContractIds =
		resourceContracts?.filter((c) => !c.is_global).map((c) => c.id) ?? [];

	const handleSubmit = async (values: ResourceFormValues) => {
		await updateResource.mutateAsync({
			id: resource.id,
			payload: {
				name: values.name,
				description: values.description,
				// collection_id: values.collection_id,
				allow_recurring: values.allow_recurring,
				blocks_only: values.blocks_only,
				is_public: values.is_public ?? false,
				visibility_group_ids: values.visibility_group_ids,
				reservation_restricted: values.reservation_restricted,
				group_ids: values.group_ids,
				// 0 clears a duration
				default_duration_minutes: values.default_duration_minutes ?? 0,
				min_duration_minutes: values.min_duration_minutes ?? 0,
				max_duration_minutes: values.max_duration_minutes ?? 0,
				auto_confirm: values.auto_confirm,
				auto_confirm_group_ids: values.auto_confirm_group_ids,
				// An empty string clears the color
				color: values.color ?? "",
				// An empty string clears the mailbox
				outlook_email: values.outlook_email ?? "",
				booking_window: values.booking_window ?? { type: "default" },
				reminders: values.reminders ?? "default",
				moderator_user_ids: values.moderator_user_ids ?? [],
				moderator_group_ids: values.moderator_group_ids ?? [],
				contract_ids: values.contract_ids,
			},
		});

		navigate({ to: "/resources/$id", params: { id: resource.id } });
	};

	return (
		<FormLayout width="guided">
			<PageHeader
				back={
					<BackLink to="/resources/$id" params={{ id: resourceId }}>
						{t("takaisinResurssiin", "Takaisin resurssiin")}
					</BackLink>
				}
				title={t("muokkaaResurssia", "Muokkaa resurssia")}
			/>
			<ResourceForm
				defaultValues={{
					name: resource.name,
					description: resource.description,
					collection_id: resource.collection_id,
					allow_recurring: resource.allow_recurring,
					blocks_only: resource.blocks_only,
					is_public: resource.is_public,
					visibility_group_ids: resource.visible_group_ids,
					reservation_restricted: resource.reservation_restricted,
					group_ids: resource.reservable_group_ids,
					default_duration_minutes: resource.default_duration_minutes,
					min_duration_minutes: resource.min_duration_minutes,
					max_duration_minutes: resource.max_duration_minutes,
					auto_confirm: resource.auto_confirm,
					auto_confirm_group_ids: resource.auto_confirm_group_ids,
					color: resource.color,
					outlook_email: resource.outlook_email,
					booking_window: resource.booking_window,
					reminders: resource.reminders,
					moderator_user_ids: moderators?.user_ids ?? [],
					moderator_group_ids: moderators?.group_ids ?? [],
					contract_ids: initialContractIds,
				}}
				onSubmit={handleSubmit}
				onCancel={() =>
					navigate({ to: "/resources/$id", params: { id: resource.id } })
				}
				isSubmitting={updateResource.isPending}
				submitLabel={t("tallennaMuutokset", "Tallenna muutokset")}
			/>
		</FormLayout>
	);
}
