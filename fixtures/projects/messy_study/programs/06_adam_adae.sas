%include "macros/mstd_setup.sas";
%include "macros/m_derive_flags.sas";

proc sort data=sdtm.ae out=work.ae_srt;
   by usubjid;
run;

data work.adae_pre;
   merge work.ae_srt (in=inae)
         adam.adsl   (in=inadsl keep=usubjid trt01p trt01pn saffl trtsdt age agegr1 sex);
   by usubjid;
   if inae and inadsl;

   astdt = input(aestdtc, yymmdd10.);
   aendt = input(aeendtc, yymmdd10.);

   /* --- severity recode: duplicated verbatim in 07_adam_advs.sas --- */
   length aesevn 8 sevcat $ 20;
   if aesev = "MILD" then do;
      aesevn = 1;
      sevcat = "Grade 1";
   end;
   else if aesev = "MODERATE" then do;
      aesevn = 2;
      sevcat = "Grade 2";
   end;
   else if aesev = "SEVERE" then do;
      aesevn = 3;
      sevcat = "Grade 3";
   end;
   else do;
      aesevn = .;
      sevcat = "Not Graded";
   end;

   if astdt ne . and trtsdt ne . and astdt >= trtsdt then _emergent = 1;
   else _emergent = 0;
   /* --- end duplicated block --- */

   aphase = "TREATMENT";
run;

%derive_flags(inds=work.adae_pre, outds=adam.adae);
