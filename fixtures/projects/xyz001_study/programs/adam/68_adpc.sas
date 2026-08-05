/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : 68_adpc.sas
  Purpose  : Build ADPC, the pharmacokinetic concentration analysis dataset.
  Inputs   : the current bioanalytical transfer named in REF.TRANSFER_LOG,
             SDTM.PC, ADAM.ADSL
  Output   : ADAM.ADPC
  Author   : Statistical Programming
  Created  : 2024-02-26
  ----------------------------------------------------------------------------
  The bioanalytical laboratory issues a new transfer at each cut and the
  dataset name carries the transfer date, so the current one is looked up in
  the transfer log rather than edited into this program at every cut. The cost
  is that the name is not in this file: a reader tracing ADPC back to its
  source has to open REF.TRANSFER_LOG and know which run this was.
  ----------------------------------------------------------------------------*/

%assert_exists(data=ref.transfer_log, minobs=1);

/* The most recent released transfer for this study. */
data _null_;
   set ref.transfer_log (where = (studyid = "&studyid" and status = "RELEASED"));
   by transferdt;
   if last.transferdt then call symputx("pkxfer", cats("raw.", memname));
run;

%put NOTE: Reading the bioanalytical transfer &pkxfer;

data work.pk_current;
   set &pkxfer;
run;

proc sort data = work.pk_current;
   by usubjid pcdtc;
run;

data adam.adpc;
   length PARAMCD $8 PARAM $60;

   merge work.pk_current (in = inpk)
         adam.adsl (in = insl keep = USUBJID TRT01P TRT01PN TRTSDT SAFFL);
   by USUBJID;
   if inpk and insl;

   PARAMCD = "XYZCONC";
   PARAM   = "XYZ Plasma Concentration (ng/mL)";

   /* Below the limit of quantification is set to zero for the summary, which
      is the SAP's rule and is flagged so the reviewer can see how many. */
   if upcase(strip(pcorres)) in ("BLQ", "<LLOQ") then do;
      AVAL   = 0;
      BLQFL  = "Y";
   end;
   else do;
      AVAL  = input(pcorres, ?? best.);
      BLQFL = "N";
   end;

   ADT = input(pcdtc, ?? is8601da.);
   format ADT is8601da.;
run;
