import { DoctorPatientChartScreen } from "@/features/doctor/DoctorPracticeScreens";
export default async function DoctorPatientChartPage({ params }: { params: Promise<{ patientId: string }> }) {
  const { patientId } = await params;
  return <DoctorPatientChartScreen patientId={patientId} />;
}
