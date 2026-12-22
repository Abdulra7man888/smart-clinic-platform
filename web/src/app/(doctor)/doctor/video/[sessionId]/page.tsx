import { DoctorLiveVideoScreen } from "@/features/doctor/DoctorClinicalScreens";
export default async function DoctorVideoPage({ params }: { params: Promise<{ sessionId: string }> }) {
  const { sessionId } = await params;
  return <DoctorLiveVideoScreen sessionId={sessionId} />;
}
