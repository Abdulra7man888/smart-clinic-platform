import { GuestVideoJoinScreen } from "@/features/public/PublicUtilityScreens";

export default async function GuestJoinPage({
  params,
}: {
  params: Promise<{ token: string }>;
}) {
  const { token } = await params;
  return <GuestVideoJoinScreen token={decodeURIComponent(token)} />;
}
