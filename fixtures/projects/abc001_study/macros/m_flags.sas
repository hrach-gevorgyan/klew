/*---------------------------------------------------------------------------
  m_flags.sas — population and analysis flags. Level 3 of the include chain.

  STATUS: not executed in SAS. Hand-written; reading-validated only.
  ---------------------------------------------------------------------------*/

/* Safety population: randomised and took at least one dose. */
%macro derive_saffl(dosed=, randfl=, out=SAFFL);
   length &out $1;
   if &randfl = "Y" and &dosed > 0 then &out = "Y";
   else &out = "N";
%mend derive_saffl;

/* ITT: randomised, regardless of dosing. */
%macro derive_ittfl(randfl=, out=ITTFL);
   length &out $1;
   if &randfl = "Y" then &out = "Y";
   else &out = "N";
%mend derive_ittfl;

/* Per-protocol: ITT, no major deviation, minimum exposure met. */
%macro derive_pprotfl(ittfl=, majordv=, expdays=, minexp=28, out=PPROTFL);
   length &out $1;
   if &ittfl = "Y" and &majordv ne "Y" and &expdays >= &minexp then &out = "Y";
   else &out = "N";
%mend derive_pprotfl;

/* Treatment-emergent: onset within the treatment-emergent window. */
%macro derive_trtemfl(astdt=, tewin1=, tewin2=, out=TRTEMFL);
   length &out $1;
   if not missing(&astdt) and &astdt >= &tewin1
      and (missing(&tewin2) or &astdt <= &tewin2) then &out = "Y";
   else &out = "N";
%mend derive_trtemfl;

/* Baseline: last non-missing assessment on or before first dose. */
%macro derive_ablfl(ady=, aval=, out=ABLFL);
   length &out $1;
   &out = "";
   if &ady <= 1 and not missing(&aval) then &out = "Y";
%mend derive_ablfl;

/* Serious adverse event roll-up across the individual seriousness criteria. */
%macro derive_aeser(out=AESERFL);
   length &out $1;
   if AESDTH = "Y" or AESLIFE = "Y" or AESHOSP = "Y"
      or AESDISAB = "Y" or AESCONG = "Y" or AESMIE = "Y" then &out = "Y";
   else &out = "N";
%mend derive_aeser;

/* Worst-case toxicity grade shift, used by the lab shift tables. */
%macro worst_grade(by=, gradevar=, out=);
   proc sql noprint;
      create table __worst as
         select &by, max(&gradevar) as &out
           from __gradesrc
          group by &by;
   quit;
%mend worst_grade;
