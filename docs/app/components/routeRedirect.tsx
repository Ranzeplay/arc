"use client";

import Link from "next/link";
import { useRouter } from "next/navigation";
import { useEffect } from "react";

export default function RouteRedirect({ href }: { href: string }) {
  const router = useRouter();

  useEffect(() => {
    router.replace(href);
  }, [href, router]);

  return (
    <main className="p-8">
      <p>
        This page has moved. Continue to{" "}
        <Link className="underline" href={href}>
          the updated reference
        </Link>
        .
      </p>
    </main>
  );
}
