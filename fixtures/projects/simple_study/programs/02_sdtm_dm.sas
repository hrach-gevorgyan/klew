/*----------------------------------------------------------------------
  Study    : ABC-001
  Program  : 02_sdtm_dm.sas
  Purpose  : Build SDTM.DM from the raw demography extract.
  Input    : RAW.DEMOG
  Output   : SDTM.DM
  ----------------------------------------------------------------------*/

data sdtm.dm;
   set raw.demog;

   length studyid $ 20 domain $ 2 usubjid $ 20 subjid $ 8;
   studyid = "ABC-001";
   domain  = "DM";
   subjid  = put(subject_number, z4.);
   usubjid = catx("-", studyid, siteid, subjid);

   length sex $ 1 armcd $ 8 arm $ 40;
   sex   = upcase(gender);
   armcd = upcase(treatment_code);

   if armcd = "PBO" then arm = "Placebo";
   else if armcd = "DRUGX" then arm = "DRUGX 10 mg";
   else arm = "Not Assigned";

   age     = floor(yrdif(birthdate, consentdate, "AGE"));
   ageu    = "YEARS";
   rfstdtc = put(firstdosedate, yymmdd10.);

   keep studyid domain usubjid subjid siteid sex age ageu armcd arm rfstdtc;
run;

proc sort data=sdtm.dm;
   by usubjid;
run;
