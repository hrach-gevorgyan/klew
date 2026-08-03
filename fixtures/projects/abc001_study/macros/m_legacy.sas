/*---------------------------------------------------------------------------
  m_legacy.sas — carried over from the ABC-000 study.

  Nothing in this study calls any of it. Kept "in case", which is how macro
  libraries grow. DEAD001 should find every macro here.

  STATUS: not executed in SAS. Hand-written; reading-validated only.
  ---------------------------------------------------------------------------*/

/* Superseded by %agegroup in m_dates.sas, which uses the protocol's bands. */
%macro old_agegroup(age=, out=);
   length &out $16;
   if      . < &age < 18 then &out = "<18";
   else if &age < 40     then &out = "18-39";
   else if &age < 65     then &out = "40-64";
   else                       &out = ">=65";
%mend old_agegroup;

/* The ABC-000 severity coding, which used a different dictionary version. */
%macro old_sevmap(sev=, out=);
   if      &sev = "MILD"     then &out = 1;
   else if &sev = "MODERATE" then &out = 2;
   else if &sev = "SEVERE"   then &out = 3;
   else                           &out = .;
%mend old_sevmap;

/* Written for a transfer format the sponsor no longer accepts. */
%macro old_transfer(ds=, file=);
   proc export data=&ds outfile="&file" dbms=tab replace;
   run;
%mend old_transfer;

/* A percentage formatter with a different rounding convention. */
%macro old_pct(n=, d=, out=);
   if &d > 0 then &out = round(100 * &n / &d, 0.1);
   else &out = .;
%mend old_pct;

/* Never finished. Left mid-implementation when the endpoint was dropped. */
%macro old_responder(data=, out=);
   data &out;
      set &data;
      if AVAL >= 50 then RESPFL = "Y";
      else RESPFL = "N";
   run;
%mend old_responder;
