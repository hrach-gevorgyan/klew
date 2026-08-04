/*---------------------------------------------------------------------------
  33_qc_adeg.sas — independent QC of ADEG.

  Produces : qc.adeg
  Reads    : sdtm.eg, adam.adsl, adam.adeg
  Spec     : validation plan section 4.4

  The comparison is deliberately not exact on AVAL. Both sides average three
  replicates and the two averaging routes differ in the last place, so a
  criterion is set and the reason is written here rather than left for
  somebody to infer from the number.

  Klew reports this as a comparison that tolerates differences, and it is
  right to. A criterion is a tolerance whether or not it is justified, and the
  justification belongs in a document a reviewer can read.

  STATUS: not executed in SAS. Hand-written; reading-validated only.
  ---------------------------------------------------------------------------*/

%include "config/study_setup.sas";
%include "macros/m_core.sas";

%assert_exists(ds=sdtm.eg);

proc means data=sdtm.eg noprint nway;
   class USUBJID VISITNUM EGTESTCD;
   var EGSTRESN;
   output out=work.qc_mean(drop=_type_ _freq_) mean=QCAVAL;
run;

data qc.adeg;
   merge work.qc_mean(in=inqc)
         adam.adsl(keep=USUBJID TRT01PN SAFFL TRTSDT in=insl);
   by USUBJID;
   if inqc and insl;

   length PARAMCD $8;
   PARAMCD = EGTESTCD;
   AVAL    = QCAVAL;

   keep USUBJID VISITNUM PARAMCD AVAL;
run;

proc sort data=qc.adeg;
   by USUBJID PARAMCD VISITNUM;
run;

proc sort data=adam.adeg out=work.prod_adeg(keep=USUBJID VISITNUM PARAMCD AVAL);
   by USUBJID PARAMCD VISITNUM;
run;

proc compare base=work.prod_adeg compare=qc.adeg criterion=1e-8 listall;
   id USUBJID PARAMCD VISITNUM;
run;

%if &sysinfo ne 0 %then %do;
   %put ERROR: ADEG QC comparison failed, sysinfo=&sysinfo;
   %abort cancel;
%end;
