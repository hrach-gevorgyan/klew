/*****************************************************************************/
/* l_16_2_7_1_sae.sas - Listing of Serious Adverse Events                  */
/* ADAM.ADAE -> l_16_2_7_1_sae.rtf                                          */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";
%include "pgm/config/study_formats.sas";
%include "pgm/macros/m_std_titles.sas";

proc sort data=adam.adae (where=(trtemfl = "Y" and aeser = "Y")) out=work.sae;
	by trt01p usubjid astdt;
run;

%m_std_open(dest="output/listings/l_16_2_7_1_sae.rtf", title1=%str(Listing 16.2.7.1  Serious Adverse Events (Safety Population)));

proc report data=work.sae nowd;
	column trt01p usubjid aedecod astdt atoxgr aerel aeout;
	define trt01p  / order "Treatment" format=$trtf.;
	define usubjid / order "Subject";
	define aedecod  / display "Preferred Term";
	define astdt     / display "Start Date" format=date9.;
	define atoxgr     / display "Grade";
	define aerel       / display "Relationship";
	define aeout         / display "Outcome";
run;

%m_std_close;
