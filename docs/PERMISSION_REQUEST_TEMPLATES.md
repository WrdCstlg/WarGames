# Project Polemos -- Owner External Data Permission Request Templates (`OD-5` / `D-020`)

> **Governance Rule (`SE-1` RACI / `OD-5` / `D-020`):** Legal agreements and external licensing correspondence are strictly **Owner-Only** actions. These templates are drafted for review, signature, and dispatch by the repository owner. Until written permission is granted and logged in `memory/DECISION_LOG.md`, Polemos enforces `LOCAL_ONLY` (`Tier L`) on COW, SIPRI, ATOP, and IISS imports and `CITE_ONLY` on Global Firepower and RAND publications.

---

## 1. Correlates of War (COW) Project -- Educational Bundling Inquiry
- **To:** COW Director & Data Host (`https://correlatesofwar.org/contact-us/`)
- **Subject:** Academic Redistribution Permission Request -- National Material Capabilities (v7.0) & State System Membership (v2024)

Dear Correlates of War Project Director,

I am writing to request written permission to bundle an unmodified educational subset of the Correlates of War National Material Capabilities (v7.0), State System Membership (v2024), Formal Alliances (v4.1), and Direct Contiguity (v3.2) datasets inside **Project Polemos**, a non-commercial open-architecture wargaming and quantitative security-studies platform designed for graduate instruction and academic research.

In strict compliance with COW's Terms and Conditions:
1. Polemos is declared and enforced at the database constraint level (`chk_license_commercial_gate`) for **non-commercial academic and educational use only**.
2. Currently, Polemos does **not** redistribute any COW files; students download COW CSV archives directly from `correlatesofwar.org` into a git-ignored local folder (`Tier L`).
3. Every screen and export displays the full mandatory dataset citation, including Singer, Bremer, and Stuckey (1972) and the exact dataset version number.

If granted written permission to bundle a pre-packaged classroom snapshot for offline university seminars, we will preserve all COW attribution notices verbatim and prohibit any commercial use.

Sincerely,  
**[Owner Name & Title]**  
**[Institution / Organization]**  
**[Contact Email]**

---

## 2. Stockholm International Peace Research Institute (SIPRI) -- >10% Educational Excerpt Request
- **To:** SIPRI Permissions (`permissions@sipri.org` / `https://www.sipri.org/about/terms-and-conditions`)
- **Subject:** Non-Commercial Academic Teaching Authorization Request -- SIPRI Military Expenditure Database

Dear SIPRI Permissions Team,

I am requesting non-commercial educational authorization regarding the SIPRI Military Expenditure Database (`1949-2025`) for graduate coursework using **Project Polemos**, an academic defense-analysis and conventional wargaming workbench.

At present, Polemos ships **zero** SIPRI series (and explicitly excludes World Bank WDI `MS.MIL.XPND.*` series sourced from SIPRI from its bundled catalog) so that we remain strictly below SIPRI's 10% fair-use threshold unless users supply their own locally downloaded SIPRI workbook. Every locally imported value displays `"Information from the Stockholm International Peace Research Institute (SIPRI), https://www.sipri.org/databases/milex"`.

We respectfully request written confirmation whether a non-commercial university classroom distribution may include an attributed historical multi-country military expenditure table exceeding 10% of the published series for offline seminar replication.

Sincerely,  
**[Owner Name & Title]**  
**[Institution / Organization]**  
**[Contact Email]**

---

## 3. International Institute for Strategic Studies (IISS) -- Institutional Classroom Import Confirmation
- **To:** IISS Subscriptions & Licensing (`mbplus@iiss.org` / Routledge Permissions)
- **Subject:** Institutional *Military Balance+* Local CSV Import Workflow Inquiry for Graduate Seminars

Dear IISS Licensing Team,

We are developing **Project Polemos**, a conventional operational wargaming and force-balance teaching platform for graduate security-studies seminars. Polemos never bundles, scrapes, or redistributes *The Military Balance* or *Military Balance+* content, and blocks third-party export of proprietary datasets in replication bundles (`chk_redistribution_gate`).

For universities holding an active institutional *Military Balance+* Tier 2 license, we would like to confirm the appropriate institutional schedule or classroom addendum allowing enrolled seminar students within the subscribing institution to load internal CSV exports locally on campus workstations with full IISS copyright notices intact.

Sincerely,  
**[Owner Name & Title]**  
**[Institution / Organization]**  
**[Contact Email]**

---

## 4. RAND Corporation -- Permission Request for Scorecard Benchmark Tables
- **To:** RAND Permissions (`permissions@rand.org`)
- **Subject:** Non-Commercial Educational Permission Request -- Selected Benchmark Tables (`RR-392-AF`, `RR-1253-A`, `RR-2402`, `RR-3144-A`)

Dear RAND Permissions Team,

I am writing to request non-commercial academic permission to include structured summary benchmark tables from the following RAND publications inside the methodology documentation of **Project Polemos**, a graduate wargaming and exploratory-analysis platform:
- Heginbotham et al. (2015), *The U.S.-China Military Scorecard*, `RR-392-AF`
- Shlapak and Johnson (2016), *Reinforcing Deterrence on NATO's Eastern Flank*, `RR-1253-A`
- Boston et al. (2018), *Assessing the Conventional Force Imbalance in Europe*, `RR-2402`
- Mazarr et al. (2021), *What Deters and Why*, `RR-3144-A`

Currently, Polemos links directly to RAND's official HTML product landing pages without bundling any RAND PDFs or reproducing copyrighted tables. Full RAND citations and report DOIs (`10.7249/*`) are displayed throughout.

Sincerely,  
**[Owner Name & Title]**  
**[Institution / Organization]**  
**[Contact Email]**

---

## 5. Global Firepower (GFP) -- Written Licensing & Methodology Inquiry
- **To:** Global Firepower Legal / Editorial Contact (`https://www.globalfirepower.com/`)
- **Subject:** Written Academic Reuse & Citation Inquiry -- Global Firepower 2026 Rankings

Dear Global Firepower Editorial Team,

We are inquiring whether Global Firepower offers a written academic data license permitting university graduate students to import annual `PwrIndx` summary figures locally for classroom comparison against Correlates of War CINC and transparent multi-factor indices. Absent written authorization and published licensing terms, our software neither scrapes `globalfirepower.com` nor bundles any Global Firepower data, and maintains an independent Open Composite Index with user-specified weights.

Sincerely,  
**[Owner Name & Title]**  
**[Institution / Organization]**  
**[Contact Email]**
