/*---------------------------------------------------------------------------
  m_lookup.sas — reference-range and dictionary lookups.

  Includes m_derive_shared.sas for %sortu. That file includes this one. The
  loop is real and is exactly what RISK003 exists to report.

  STATUS: not executed in SAS. Hand-written; reading-validated only.
  ---------------------------------------------------------------------------*/

%include "macros/m_derive_shared.sas";

%macro apply_ranges(data=, out=, ranges=ref.lab_ranges);
   proc sql;
      create table &out as
         select a.*, b.LOWER, b.UPPER, b.UNIT as REFUNIT
           from &data as a
           left join &ranges as b
             on a.PARAMCD = b.PARAMCD and a.SEX = b.SEX;
   quit;

   data &out;
      set &out;
      length ANRIND $8;
      if      not missing(AVAL) and AVAL < LOWER then ANRIND = "LOW";
      else if not missing(AVAL) and AVAL > UPPER then ANRIND = "HIGH";
      else if not missing(AVAL)                  then ANRIND = "NORMAL";
   run;
%mend apply_ranges;

%macro apply_meddra(data=, out=, dict=dict.meddra_pt);
   proc sql;
      create table &out as
         select a.*, b.SOC as AEBODSYS, b.PT as AEDECOD, b.SOCCD as AEBDSYCD
           from &data as a
           left join &dict as b
             on upcase(a.AETERM) = upcase(b.LLT);
   quit;
%mend apply_meddra;

%macro apply_whodd(data=, out=, dict=dict.whodrug);
   proc sql;
      create table &out as
         select a.*, b.ATC2 as CMCLAS, b.PREFERRED as CMDECOD
           from &data as a
           left join &dict as b
             on upcase(a.CMTRT) = upcase(b.TRADENAME);
   quit;
%mend apply_whodd;
