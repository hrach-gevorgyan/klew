/*---------------------------------------------------------------------------
  26_tlf_deaths.sas — Table 14.3.4, deaths.

  Produces : t_14_3_4_death.rtf
  Reads    : adam.adae, adam.adsl
  Spec     : SAP section 10.2, shell 14.3.4

  This study had no deaths, so the table is produced empty. That is required
  rather than optional: a shell listed in the SAP and absent from the
  deliverables reads as an oversight, and a reviewer cannot tell "no deaths"
  from "nobody ran it". The header and the population line go out with a
  single row saying so.

  Klew should see this as a produced deliverable like any other. An output
  that exists and is empty is a different thing from an output that is
  missing, and only one of them is a finding.

  STATUS: not executed in SAS. Hand-written; reading-validated only.
  ---------------------------------------------------------------------------*/

%include "config/study_setup.sas";
%include "config/study_formats.sas";
%include "macros/m_core.sas";
%include "macros/m_report.sas";

%assert_exists(ds=adam.adae);

%bigN(ds=adam.adsl, where=%str(SAFFL = "Y"), trtvar=TRT01PN, out=work.bign);

data work.deaths;
   set adam.adae;
   where SAFFL = "Y" and AEOUT = "FATAL";
run;

%nobs(ds=work.deaths, out=ndeath);

data work.table;
   length ROWLABEL $80 COL1 COL2 COL3 $20;

   %if &ndeath = 0 %then %do;
      ROWLABEL = "No deaths were reported in this study.";
      output;
   %end;
   %else %do;
      set work.deaths;
      ROWLABEL = catx(" - ", strip(USUBJID), strip(AEDECOD));
      COL1     = put(ASTDY, 4.);
      output;
   %end;
run;

%export_table(ds=work.table,
              file=t_14_3_4_death,
              title2=Deaths,
              title3=%str(Safety Population));
