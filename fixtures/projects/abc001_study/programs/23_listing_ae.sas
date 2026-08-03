/*---------------------------------------------------------------------------
  23_listing_ae.sas - Listing 16.2.7.1, serious adverse events.

  Produces : l_16_2_7_1_sae.rtf
  Reads    : adam.adae, adam.adsl
  Spec     : SAP section 11, shell 16.2.7.1

  STATUS: not executed in SAS. Hand-written for Klew's fixture corpus and
  validated by reading only.
  ---------------------------------------------------------------------------*/

%include "config/study_setup.sas";
%include "config/study_formats.sas";
%include "macros/m_core.sas";
%include "macros/m_report.sas";

%assert_exists(ds=adam.adae);

data work.sae;
   set adam.adae;
   where SAFFL = "Y" and AESERFL = "Y";
run;

proc sql;
   create table work.sae_full as
      select a.*, b.AGE, b.SITEID, b.SUBJID
        from work.sae as a
        left join adam.adsl as b
          on a.USUBJID = b.USUBJID;
quit;

data work.l_sae;
   set work.sae_full;
   length SUBJ $20 AGESEX $16 ONSET $30 OUTCOME $40 ACTION $40 DUR $16;

   SUBJ   = catx("/", SITEID, SUBJID);
   AGESEX = cats(put(AGE, best.), "/", SEX);

   if not missing(ASTDT) then
      ONSET = cats(put(ASTDT, date9.), " (Day ", put(ASTDY, best.), ")");
   else ONSET = "Unknown";

   if not missing(ADURN) then DUR = cats(put(ADURN, best.), " days");
   else if AEOUT = "NOT RECOVERED/NOT RESOLVED" then DUR = "Ongoing";
   else DUR = "";

   OUTCOME = propcase(AEOUT);
   ACTION  = propcase(AEACN);

   keep SUBJ AGESEX TRT01P AEDECOD AEBODSYS ONSET DUR ASEV AREL OUTCOME ACTION;
run;

proc sort data=work.l_sae;
   by SUBJ ONSET AEDECOD;
run;

%export_listing(ds=work.l_sae,
                file=l_16_2_7_1_sae,
                title2=Listing 16.2.7.1 - Serious Adverse Events,
                by=subject and onset date);
