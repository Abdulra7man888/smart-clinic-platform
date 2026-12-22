import { PatientFollowUpReviewScreen } from "@/features/patient/PatientTelemedScreens";

export default async function PatientFollowUpPage({
  params,
}: {
  params: Promise<{ encounterId: string }>;
}) {
  const { encounterId } = await params;
  return <PatientFollowUpReviewScreen encounterId={encounterId} />;
}
