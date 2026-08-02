/*----------------------------------------------------------------------------
  Program   : 03_adam_adsl.sas
  Study     : ABC-001
  Purpose   : Subject-level analysis dataset.
  Inputs    : SDTM.DM
  Outputs   : ADAM.ADSL
  Notes     : Population flags come from %population_flags so that every
              dataset in the study applies the same definition.
  ----------------------------------------------------------------------------*/

%include "config/study_setup.sas";
%include "macros/mac_population_flags.sas";

data work.adsl_pre;
   set sdtm.dm;

   attrib trt01p  length = $ 40 label = "Planned Treatment for Period 01"
          trt01pn length =    8 label = "Planned Treatment for Period 01 (N)"
          agegr1  length = $ 10 label = "Pooled Age Group 1";

   trt01p = arm;

   select (armcd);
      when ("PBO")   trt01pn = 0;
      when ("DRUGX") trt01pn = 1;
      otherwise      trt01pn = .;
   end;

   /* Age grouping follows the SAP; the boundary is inclusive at 65. */
   if missing(age) then agegr1 = "Missing";
   else if age < 65 then agegr1 = "<65";
   else agegr1 = ">=65";

   trtsdt = input(rfstdtc, yymmdd10.);
   format trtsdt date9.;
run;

%population_flags(inds=work.adsl_pre, outds=adam.adsl);

proc sort data=adam.adsl;
   by usubjid;
run;
