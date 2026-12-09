// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

import type { MetadataRoute } from 'next';
import { siteUrl } from '@/lib/shared';

export const dynamic = 'force-static';

export default function robots(): MetadataRoute.Robots {
  return {
    rules: [
      { userAgent: '*', allow: '/' },
      // GitHub Pages can't send X-Robots-Tag, so keep Google from indexing the Markdown copies
      // meant for agents; the HTML pages are the ones to rank. Other crawlers still read them.
      { userAgent: 'Googlebot', allow: '/', disallow: '/*.md$' },
    ],
    sitemap: new URL('sitemap.xml', siteUrl).href,
  };
}
