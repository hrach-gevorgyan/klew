/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : 62_bds_builder.sas
  Purpose  : Build the remaining BDS datasets from the parameter control table.
  Inputs   : REF.BDS_CONTROL, SDTM.*, ADAM.ADSL
  Output   : ADAM.ADEG, ADAM.ADCM, ADAM.ADEX, ADAM.ADMH
  Author   : Statistical Programming
  Created  : 2023-09-18
  ----------------------------------------------------------------------------
  The domains below differ only in which SDTM dataset they read and which
  variables carry the value, so they are driven from a control table rather
  than written out four times. The cost is that the dataset names are not in
  this file: they are in REF.BDS_CONTROL, and a reader tracing ADEG back to
  its source has to open that table.
  ----------------------------------------------------------------------------*/

%assert_exists(data=ref.bds_control, minobs=1);

/* One pass per row of the control table. The source and target names come
   from the data, so they are not readable from this program. */
data _null_;
   set ref.bds_control;
   call symputx(cats("srcdom", _n_), srcdomain);
   call symputx(cats("tgtds",  _n_), targetds);
   call symputx(cats("valvar", _n_), valuevar);
   call symputx("n_bds", _n_);
run;

%macro build_bds();

   %local i;
   %do i = 1 %to &n_bds;

      %let src = &&srcdom&i;
      %let tgt = &&tgtds&i;
      %let val = &&valvar&i;

      data work.&tgt._pre;
         length PARAMCD $8 PARAM $60 AVISIT $40;
         merge sdtm.&src (in = a)
               adam.adsl (in = b keep = USUBJID TRT01P TRT01PN TRTSDT SAFFL);
         by USUBJID;
         if a and b;

         AVAL = &val;
         %visit_window(ady=ADY,
                       targets=1 14 28 56 84 168 252 364,
                       windows=-6 7 8 21 22 42 43 70 71 126 127 210 211 308 309 420,
                       avisitn=AVISITN, avisit=AVISIT);
      run;

      proc sort data = work.&tgt._pre out = adam.&tgt;
         by USUBJID PARAMCD AVISITN;
      run;

   %end;

%mend build_bds;

%build_bds();

/* The per-domain post-processing steps are held in a control dataset and
   submitted here. Each is a complete statement written by the standards
   group; what runs is whatever the table holds at run time. */
data _null_;
   set ref.bds_postprocess;
   call execute(stmt);
run;
