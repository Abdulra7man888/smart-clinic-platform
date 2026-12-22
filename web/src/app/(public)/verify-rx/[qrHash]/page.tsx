import { VerifyRxScreen } from "@/features/public/PublicUtilityScreens";

export default async function VerifyRxPage({
  params,
}: {
  params: Promise<{ qrHash: string }>;
}) {
  const { qrHash } = await params;
  return <VerifyRxScreen qrHash={decodeURIComponent(qrHash)} />;
}
