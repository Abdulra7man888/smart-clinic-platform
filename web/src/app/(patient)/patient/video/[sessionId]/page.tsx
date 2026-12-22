import { PatientLiveVideoScreen } from "@/features/patient/PatientTelemedScreens";

export default async function PatientVideoPage({
  params,
}: {
  params: Promise<{ sessionId: string }>;
}) {
  const { sessionId } = await params;
  return <PatientLiveVideoScreen sessionId={sessionId} />;
}
