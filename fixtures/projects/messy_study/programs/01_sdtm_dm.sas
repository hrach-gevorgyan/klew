/*----------------------------------------------------------------------
  Study    : ABC-001
  Program  : 01_sdtm_dm.sas
  Purpose  : SDTM DM domain.
  Input    : RAW.DEMOG, RAW.ENROLL
  Output   : SDTM.DM
  ----------------------------------------------------------------------*/

%include "macros/mstd_setup.sas";

proc sort data=raw.demog out=work.demog_srt;
   by subject_number;
run;

proc sort data=raw.enroll out=work.enroll_srt (keep=subject_number siteid firstdosedate);
   by subject_number;
run;

data sdtm.dm;
   merge work.demog_srt  (in=indemog)
         work.enroll_srt (in=inenroll);
   by subject_number;

   if indemog;

   length studyid $ 20 domain $ 2 usubjid $ 20 subjid $ 8 sex $ 1 arm $ 40 armcd $ 8;

   studyid = "&studyid";
   domain  = "DM";
   subjid  = put(subject_number, z4.);
   usubjid = catx("-", studyid, siteid, subjid);

   sex   = upcase(substr(gender, 1, 1));
   armcd = upcase(treatment_code);

   select (armcd);
      when ("PBO")   arm = "Placebo";
      when ("DRUGX") arm = "&compound 10 mg";
      otherwise      arm = "Not Assigned";
   end;

   age     = floor(yrdif(birthdate, consentdate, "AGE"));
   ageu    = "YEARS";
   rfstdtc = put(firstdosedate, yymmdd10.);

   keep studyid domain usubjid subjid siteid sex age ageu armcd arm rfstdtc;
run;

%check_dup(ds=sdtm.dm, by=usubjid, out=work.dm_dups);
