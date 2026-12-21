import { getScreenSpec } from "@/lib/screen-registry";
import { ScreenPlaceholder } from "@/ui/ScreenPlaceholder";

export default function ScreenSCR005Page() {
  return <ScreenPlaceholder screen={getScreenSpec("SCR-005")} />;
}
