import { getScreenSpec } from "@/lib/screen-registry";
import { ScreenPlaceholder } from "@/ui/ScreenPlaceholder";

export default function ScreenSCR014Page() {
  return <ScreenPlaceholder screen={getScreenSpec("SCR-014")} />;
}
