import { notFound } from "next/navigation";

/** Any address under a locale that no page matches: our translated not-found page (QA). */
export default function UnknownPage() {
  notFound();
}
