import { getScreenSpec } from "@/lib/screen-registry";
import { ScreenPlaceholder } from "@/ui/ScreenPlaceholder";

export default function ScreenSCR006Page() {
  return <ScreenPlaceholder screen={getScreenSpec("SCR-006")} />;
}
