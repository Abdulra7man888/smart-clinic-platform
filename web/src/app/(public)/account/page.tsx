import { getScreenSpec } from "@/lib/screen-registry";
import { ScreenPlaceholder } from "@/ui/ScreenPlaceholder";

export default function ScreenSCR008Page() {
  return <ScreenPlaceholder screen={getScreenSpec("SCR-008")} />;
}
