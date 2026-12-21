import { getScreenSpec } from "@/lib/screen-registry";
import { ScreenPlaceholder } from "@/ui/ScreenPlaceholder";

export default function ScreenSCR030Page() {
  return <ScreenPlaceholder screen={getScreenSpec("SCR-030")} />;
}
