import { PatientWaitingRoomScreen } from "@/features/patient/PatientTelemedScreens";

export default async function PatientWaitingRoomPage({
  params,
}: {
  params: Promise<{ id: string }>;
}) {
  const { id } = await params;
  return <PatientWaitingRoomScreen appointmentId={id} />;
}
