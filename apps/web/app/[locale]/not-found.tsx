import { useTranslations } from "next-intl";
import { Link } from "@/i18n/navigation";

/**
 * The translated not-found page. It renders inside the locale layout, which reads this request's
 * nonce, so it is rendered per request and its scripts pass the CSP (QA).
 */
export default function NotFound() {
  const t = useTranslations("notFound");
  return (
    <main className="grid min-h-dvh place-items-center p-6">
      <div className="flex max-w-[480px] flex-col items-center gap-3 text-center">
        <p className="num text-caption text-text-3">404</p>
        <h1 className="text-title">{t("title")}</h1>
        <p className="text-body text-text-2">{t("body")}</p>
        <div className="mt-2 flex gap-3">
          <Link href="/lab" className="rounded-md bg-accent px-3 py-1.5 text-body font-semibold text-on-accent hover:opacity-90">
            {t("lab")}
          </Link>
          <Link href="/learn" className="rounded-md border border-border px-3 py-1.5 text-body hover:bg-surface-2">
            {t("learn")}
          </Link>
        </div>
      </div>
    </main>
  );
}
