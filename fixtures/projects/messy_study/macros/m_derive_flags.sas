/*----------------------------------------------------------------------
  m_derive_flags.sas - population and treatment-emergent flags.
  Called from six programs: the single point of failure in this project.
  ----------------------------------------------------------------------*/

%macro derive_flags(inds=, outds=, popfl=SAFFL, trtvar=trt01p);

   %if %length(&inds) = 0 or %length(&outds) = 0 %then %do;
      %put ERROR: derive_flags requires inds= and outds=.;
      %return;
   %end;

   data &outds;
      set &inds;

      length &popfl $ 1 trtemfl $ 1;

      if rfstdtc ne " " then &popfl = "Y";
      else &popfl = "N";

      if &popfl = "Y" and astdt >= trtsdt and astdt ne . then trtemfl = "Y";
      else trtemfl = "N";

      if missing(&trtvar) then &trtvar = "Not Treated";
   run;

   %chkobs(ds=&outds);

%mend derive_flags;
