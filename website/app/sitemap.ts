// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

import type { MetadataRoute } from 'next';
import { siteUrl } from '@/lib/shared';
import { source } from '@/lib/source';

export const dynamic = 'force-static';

export default function sitemap(): MetadataRoute.Sitemap {
  const paths = ['/', '/playground/', '/calculator/', ...source.getPages().map((page) => `${page.url}/`)];
  return paths.map((path) => ({ url: new URL(path, siteUrl).href }));
}
