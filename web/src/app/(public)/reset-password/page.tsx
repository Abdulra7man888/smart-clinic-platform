import { getScreenSpec } from "@/lib/screen-registry";
import { ScreenPlaceholder } from "@/ui/ScreenPlaceholder";

export default function ScreenSCR003Page() {
  return <ScreenPlaceholder screen={getScreenSpec("SCR-003")} />;
}
