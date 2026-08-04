/*---------------------------------------------------------------------------
  40_listing_conmeds.sas — Listing 16.2.4.2, concomitant medications.

  Produces : l_16_2_4_2_cm.rtf
  Reads    : adam.adcm
  Spec     : SAP section 11, shell 16.2.4.2

  Prior and concomitant medications in one listing, with the period shown per
  row rather than split into two listings. A medication that spans first dose
  is one medication, and printing it twice under two headings invites a
  reviewer to count it twice.

  STATUS: not executed in SAS. Hand-written; reading-validated only.
  ---------------------------------------------------------------------------*/

%include "config/study_setup.sas";
%include "config/study_formats.sas";
%include "macros/m_core.sas";
%include "macros/m_report.sas";

%assert_exists(ds=adam.adcm);

data work.l_cm;
   set adam.adcm;

   length SUBJ $40 PERIOD $30 DOSETXT $40 DATETXT $40;

   SUBJ = strip(USUBJID);

   if PRIORFL = "Y" and CMONTRT = "Y" then PERIOD = "Prior and concomitant";
   else if CMONTRT = "Y"              then PERIOD = "Concomitant";
   else if PRIORFL = "Y"              then PERIOD = "Prior";
   else                                    PERIOD = "Not classified";

   if not missing(CMDOSE) then
      DOSETXT = catx(" ", put(CMDOSE, best.), strip(CMDOSU), strip(CMROUTE));
   else DOSETXT = strip(CMROUTE);

   if CMENRTPT = "ONGOING" then
      DATETXT = catx(" ", put(ASTDT, date9.), "- ongoing");
   else if not missing(AENDT) then
      DATETXT = catx(" ", put(ASTDT, date9.), "-", put(AENDT, date9.));
   else
      DATETXT = put(ASTDT, date9.);

   keep SUBJ TRT01P CMDECOD CMTRT CMINDC DOSETXT DATETXT PERIOD;
run;

proc sort data=work.l_cm;
   by SUBJ CMDECOD DATETXT;
run;

%export_listing(ds=work.l_cm,
                file=l_16_2_4_2_cm,
                title2=%str(Prior and Concomitant Medications),
                by=subject and medication);
