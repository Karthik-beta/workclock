// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

import type { Metadata } from 'next';
import { Calculator } from '@/components/calculator/calculator';
import { SiteFooter } from '@/components/site-footer';

export const metadata: Metadata = {
  title: 'Working hours and SLA due date calculator',
  description:
    'Find when an SLA is due, or how much working time lies between two times, with working days, hours, a break, holidays and a time zone.',
  alternates: { canonical: '/calculator/' },
};

export default function CalculatorPage() {
  return (
    <>
      <div id="main-content" className="landing-container w-full py-12 lg:py-16">
        <h1 className="text-h1 text-text">Working hours calculator</h1>
        <p className="mt-3 max-w-[640px] text-lead text-text-2">
          Find when something is due, or the working time between two times. Everything is computed
          in your browser, and a copied link keeps the inputs after the # sign, which is not sent to
          a server.
        </p>
        <div className="mt-10">
          <Calculator />
        </div>
      </div>
      <SiteFooter />
    </>
  );
}
