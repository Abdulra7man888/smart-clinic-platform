import { DoctorNoteSignOffScreen } from "@/features/doctor/DoctorClinicalScreens";
export default async function DoctorNotePage({ params }: { params: Promise<{ noteId: string }> }) {
  const { noteId } = await params;
  return <DoctorNoteSignOffScreen noteId={noteId} />;
}
